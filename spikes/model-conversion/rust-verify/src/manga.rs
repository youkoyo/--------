//! manga-ocr（mayocream/manga-ocr-onnx）Rust ort 验证。
//!
//! ViT encoder + BERT decoder，贪心解码（验证管线可行性足够；
//! beam search 属 Task 7 集成时的工程细节，可参照 manga-ocr-rs crate）。
//!
//! 模型接口（optimum VisionEncoderDecoder 标准导出）：
//!   encoder_model.onnx: 输入 pixel_values [1,3,224,224] f32（0.5/0.5 归一化）
//!                       输出 last_hidden_state [1,196,768]
//!   decoder_model.onnx: 输入 input_ids [1,T] i64 + encoder_hidden_states
//!                       (+ 可选 attention_mask / encoder_attention_mask)
//!                       输出 logits [1,T,6144]
//! 特殊 token：0=<pad> 2=[CLS]=start 3=[SEP]=eos，max 300 步。

use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};
use image::imageops::FilterType;
use image::GenericImageView;
use ndarray::{Array2, Array3, Array4};

use crate::util::{char_accuracy, OcrEntry, OcrModelReport};

const START_ID: i64 = 2;
const EOS_ID: i64 = 3;
const MAX_STEPS: usize = 300;
const INPUT: usize = 224;

fn preprocess(img: &image::DynamicImage) -> Array4<f32> {
    let resized = img.resize_exact(INPUT as u32, INPUT as u32, FilterType::Triangle);
    let mut tensor = Array4::<f32>::zeros((1, 3, INPUT, INPUT));
    for y in 0..INPUT as u32 {
        for x in 0..INPUT as u32 {
            let p = resized.get_pixel(x, y);
            for c in 0..3 {
                tensor[[0, c, y as usize, x as usize]] = (p[c] as f32 / 255.0 - 0.5) / 0.5;
            }
        }
    }
    tensor
}

pub fn run(models_dir: &Path, cases: &[(String, String)]) -> Result<OcrModelReport> {
    let load_start = Instant::now();
    let mut encoder = ort::session::Session::builder()?
        .commit_from_file(models_dir.join("encoder_model.onnx"))
        .context("加载 encoder_model.onnx")?;
    let mut decoder = ort::session::Session::builder()?
        .commit_from_file(models_dir.join("decoder_model.onnx"))
        .context("加载 decoder_model.onnx")?;
    let load_ms = load_start.elapsed().as_secs_f64() * 1000.0;

    let vocab: Vec<String> = std::fs::read_to_string(models_dir.join("vocab.txt"))?
        .lines()
        .map(|l| l.to_string())
        .collect();
    eprintln!("[manga] vocab={} tokens", vocab.len());

    // 记录实际 I/O 名，便于报告与排错
    let enc_in: Vec<String> = encoder.inputs().iter().map(|i| i.name().to_string()).collect();
    let dec_in: Vec<String> = decoder.inputs().iter().map(|i| i.name().to_string()).collect();
    eprintln!("[manga] encoder inputs: {enc_in:?}; decoder inputs: {dec_in:?}");
    let has_dec_mask = dec_in.iter().any(|n| n == "attention_mask");
    let has_enc_mask = dec_in.iter().any(|n| n == "encoder_attention_mask");

    let mut entries = Vec::new();
    for (fixture, truth) in cases {
        let img = image::open(fixture).with_context(|| format!("打开 {fixture}"))?;
        let pixel = preprocess(&img);

        let infer_start = Instant::now();
        let enc_outputs = encoder.run(ort::inputs![
            "pixel_values" => ort::value::TensorRef::from_array_view(pixel.view())?
        ])?;
        let (shape, data) = enc_outputs[0].try_extract_tensor::<f32>()?;
        let (seq, hidden) = (shape[1] as usize, shape[2] as usize);
        let enc_hidden = Array3::from_shape_vec((1, seq, hidden), data.to_vec())?;
        drop(enc_outputs);

        let mut ids: Vec<i64> = vec![START_ID];
        let mut steps = 0;
        loop {
            let ids_arr = Array2::from_shape_vec((1, ids.len()), ids.clone())?;
            let outputs = match (has_dec_mask, has_enc_mask) {
                (true, true) => {
                    let dec_mask = Array2::<i64>::ones((1, ids.len()));
                    let enc_mask = Array2::<i64>::ones((1, seq));
                    decoder.run(ort::inputs![
                        "input_ids" => ort::value::TensorRef::from_array_view(ids_arr.view())?,
                        "attention_mask" => ort::value::TensorRef::from_array_view(dec_mask.view())?,
                        "encoder_hidden_states" => ort::value::TensorRef::from_array_view(enc_hidden.view())?,
                        "encoder_attention_mask" => ort::value::TensorRef::from_array_view(enc_mask.view())?
                    ])?
                }
                (false, true) => {
                    let enc_mask = Array2::<i64>::ones((1, seq));
                    decoder.run(ort::inputs![
                        "input_ids" => ort::value::TensorRef::from_array_view(ids_arr.view())?,
                        "encoder_hidden_states" => ort::value::TensorRef::from_array_view(enc_hidden.view())?,
                        "encoder_attention_mask" => ort::value::TensorRef::from_array_view(enc_mask.view())?
                    ])?
                }
                (true, false) => {
                    let dec_mask = Array2::<i64>::ones((1, ids.len()));
                    decoder.run(ort::inputs![
                        "input_ids" => ort::value::TensorRef::from_array_view(ids_arr.view())?,
                        "attention_mask" => ort::value::TensorRef::from_array_view(dec_mask.view())?,
                        "encoder_hidden_states" => ort::value::TensorRef::from_array_view(enc_hidden.view())?
                    ])?
                }
                (false, false) => decoder.run(ort::inputs![
                    "input_ids" => ort::value::TensorRef::from_array_view(ids_arr.view())?,
                    "encoder_hidden_states" => ort::value::TensorRef::from_array_view(enc_hidden.view())?
                ])?,
            };
            let (lshape, logits) = outputs[0].try_extract_tensor::<f32>()?;
            let vocab_n = lshape[lshape.len() - 1] as usize;
            let last = &logits[logits.len() - vocab_n..];
            let next = last
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
                .map(|(i, _)| i as i64)
                .context("logits 为空")?;
            steps += 1;
            if next == EOS_ID || steps >= MAX_STEPS {
                break;
            }
            ids.push(next);
        }
        let infer_ms = infer_start.elapsed().as_secs_f64() * 1000.0;

        let text: String = ids[1..]
            .iter()
            .filter_map(|&id| vocab.get(id as usize))
            .filter(|t| !t.starts_with('[') && !t.starts_with('<'))
            .map(String::as_str)
            .collect::<String>()
            // manga-ocr 训练数据以全角空格分隔竖排列，比对时去掉
            .replace([' ', '　'], "");
        entries.push(OcrEntry {
            fixture: fixture.clone(),
            truth: truth.clone(),
            exact: text == *truth,
            char_acc: char_accuracy(truth, &text),
            text,
            steps,
            infer_ms,
        });
    }

    Ok(OcrModelReport {
        model: "manga-ocr (mayocream/manga-ocr-onnx, 贪心解码)".into(),
        files: vec!["encoder_model.onnx".into(), "decoder_model.onnx".into(), "vocab.txt".into()],
        load_ms,
        entries,
    })
}
