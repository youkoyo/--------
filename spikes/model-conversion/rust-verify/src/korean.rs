//! 韩语 PP-OCRv5 mobile rec（monkt/paddleocr-onnx）Rust ort 验证。
//!
//! 模型接口（config.json）：
//!   输入 [batch,3,32,dynamic_width] f32，高 32 等比缩放，(x/255-0.5)/0.5
//!   输出 [batch, seq, classes] f32，CTC 解码：0=blank，id-1 → dict.txt 行

use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};
use image::imageops::FilterType;
use image::GenericImageView;
use ndarray::Array4;

use crate::util::{char_accuracy, OcrEntry, OcrModelReport};

// 实测模型期望输入高 48（config.json 写 32 与实际不符，以 onnx 输入维度为准）
const REC_H: u32 = 48;

fn preprocess(img: &image::DynamicImage) -> Array4<f32> {
    let (w, h) = img.dimensions();
    let new_w = ((w as f32 * REC_H as f32 / h as f32).round() as u32).max(1);
    let resized = img.resize_exact(new_w, REC_H, FilterType::Triangle);
    let mut tensor = Array4::<f32>::zeros((1, 3, REC_H as usize, new_w as usize));
    for y in 0..REC_H {
        for x in 0..new_w {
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
    let mut session = ort::session::Session::builder()?
        .commit_from_file(models_dir.join("rec.onnx"))
        .context("加载 korean rec.onnx")?;
    let load_ms = load_start.elapsed().as_secs_f64() * 1000.0;

    let dict: Vec<String> = std::fs::read_to_string(models_dir.join("dict.txt"))?
        .lines()
        .map(|l| l.to_string())
        .collect();
    let input_names: Vec<String> = session.inputs().iter().map(|i| i.name().to_string()).collect();
    eprintln!("[korean] dict={} chars; inputs: {input_names:?}", dict.len());
    let input_name = input_names.first().cloned().context("rec.onnx 无输入")?;

    let mut entries = Vec::new();
    for (fixture, truth) in cases {
        let img = image::open(fixture).with_context(|| format!("打开 {fixture}"))?;
        let tensor = preprocess(&img);

        let infer_start = Instant::now();
        let outputs = session.run(ort::inputs![
            input_name.clone() => ort::value::TensorRef::from_array_view(tensor.view())?
        ])?;
        let (shape, data) = outputs[0].try_extract_tensor::<f32>()?;
        let seq = shape[1] as usize;
        let classes = shape[2] as usize;

        // CTC 贪心：逐步 argmax → 合并重复 → 去 blank(0)
        let mut prev: Option<usize> = None;
        let mut text = String::new();
        for t in 0..seq {
            let row = &data[t * classes..(t + 1) * classes];
            let idx = row
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
                .map(|(i, _)| i)
                .context("logits 为空")?;
            if idx != 0 && Some(idx) != prev {
                if let Some(ch) = dict.get(idx - 1) {
                    text.push_str(ch);
                }
            }
            prev = Some(idx);
        }
        let infer_ms = infer_start.elapsed().as_secs_f64() * 1000.0;

        let text_norm = text.replace(' ', "");
        let truth_norm = truth.replace(' ', "");
        entries.push(OcrEntry {
            fixture: fixture.clone(),
            truth: truth.clone(),
            exact: text_norm == truth_norm,
            char_acc: char_accuracy(&truth_norm, &text_norm),
            text,
            steps: seq,
            infer_ms,
        });
    }

    Ok(OcrModelReport {
        model: "korean PP-OCRv5 mobile rec (monkt/paddleocr-onnx)".into(),
        files: vec!["rec.onnx".into(), "dict.txt".into()],
        load_ms,
        entries,
    })
}
