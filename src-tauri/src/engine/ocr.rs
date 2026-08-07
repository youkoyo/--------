//! OCR 适配器封装：竖排日文走 manga-ocr，英/韩走 PP-OCR 家族。
//! 演化自 spikes/model-conversion/rust-verify（Task 7A 已验证三条链路）。
//!
//! - 会话常驻并懒加载：首次识别某语言时才加载对应模型（manga-ocr 加载约 0.5s，不能按页加载）
//! - 缺模型返回 NeedModel 可恢复状态（前端据此触发下载后重试），不崩溃
//!
//! manga-ocr 解码当前为贪心（Task 7A 验证 acc 0.926）；
//! beam search + KV 缓存属后续性能优化（参照 manga-ocr-rs crate）。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};
use ndarray::{Array2, Array3, Array4};

use super::{EngineError, OcrEngine};

/// 按语言分派的适配器入口。
pub struct AdapterOcr {
    models_dir: PathBuf,
    adapters: Mutex<HashMap<String, Arc<dyn OcrEngine>>>,
}

impl AdapterOcr {
    pub fn new(models_dir: PathBuf) -> Self {
        Self {
            models_dir,
            adapters: Mutex::new(HashMap::new()),
        }
    }

    fn adapter_for(&self, language: &str) -> Result<Arc<dyn OcrEngine>, EngineError> {
        let mut adapters = self
            .adapters
            .lock()
            .map_err(|_| EngineError::failed("OCR 适配器忙，请重试"))?;
        if let Some(a) = adapters.get(language) {
            return Ok(a.clone());
        }
        let adapter: Arc<dyn OcrEngine> = match language {
            "ja" => Arc::new(MangaAdapter::load(&self.models_dir.join("manga-ocr"))?),
            "ko" => Arc::new(PpOcrAdapter::load(&self.models_dir.join("korean-rec"))?),
            "en" => Arc::new(PpOcrAdapter::load(&self.models_dir.join("english-rec"))?),
            other => return Err(EngineError::failed(format!("不支持的语言：{other}"))),
        };
        adapters.insert(language.to_string(), adapter.clone());
        Ok(adapter)
    }
}

impl OcrEngine for AdapterOcr {
    fn recognize(
        &self,
        crop: &DynamicImage,
        vertical: bool,
        language: &str,
    ) -> Result<String, EngineError> {
        self.adapter_for(language)?
            .recognize(crop, vertical, language)
    }
}

// ---------- manga-ocr（ViT encoder + BERT decoder，贪心解码）----------

const MANGA_START_ID: i64 = 2; // [CLS]
const MANGA_EOS_ID: i64 = 3; // [SEP]
const MANGA_MAX_STEPS: usize = 300;
const MANGA_INPUT: usize = 224;

pub struct MangaAdapter {
    encoder: Mutex<ort::session::Session>,
    decoder: Mutex<ort::session::Session>,
    vocab: Vec<String>,
}

impl MangaAdapter {
    pub fn load(dir: &Path) -> Result<Self, EngineError> {
        for f in ["encoder_model.onnx", "decoder_model.onnx", "vocab.txt"] {
            if !dir.join(f).exists() {
                return Err(EngineError::need_model("manga-ocr"));
            }
        }
        let encoder = load_session(&dir.join("encoder_model.onnx"))?;
        let decoder = load_session(&dir.join("decoder_model.onnx"))?;
        let vocab: Vec<String> = std::fs::read_to_string(dir.join("vocab.txt"))
            .map_err(|e| EngineError::failed(format!("读取 vocab.txt：{e}")))?
            .lines()
            .map(|l| l.to_string())
            .collect();
        Ok(Self {
            encoder: Mutex::new(encoder),
            decoder: Mutex::new(decoder),
            vocab,
        })
    }
}

impl OcrEngine for MangaAdapter {
    fn recognize(
        &self,
        crop: &DynamicImage,
        _vertical: bool,
        _language: &str,
    ) -> Result<String, EngineError> {
        let resized =
            crop.resize_exact(MANGA_INPUT as u32, MANGA_INPUT as u32, FilterType::Triangle);
        let mut pixel = Array4::<f32>::zeros((1, 3, MANGA_INPUT, MANGA_INPUT));
        for y in 0..MANGA_INPUT as u32 {
            for x in 0..MANGA_INPUT as u32 {
                let p = resized.get_pixel(x, y);
                for c in 0..3 {
                    pixel[[0, c, y as usize, x as usize]] = (p[c] as f32 / 255.0 - 0.5) / 0.5;
                }
            }
        }

        let mut encoder = lock(&self.encoder)?;
        let enc_outputs = encoder
            .run(ort::inputs![
                "pixel_values" => ort::value::TensorRef::from_array_view(pixel.view())
                    .map_err(|e| EngineError::failed(format!("构造张量：{e}")))?
            ])
            .map_err(|e| EngineError::failed(format!("manga-ocr encoder 推理：{e}")))?;
        let (shape, data) = enc_outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| EngineError::failed(format!("manga-ocr encoder 输出：{e}")))?;
        let (seq, hidden) = (shape[1] as usize, shape[2] as usize);
        let enc_hidden = Array3::from_shape_vec((1, seq, hidden), data.to_vec())
            .map_err(|e| EngineError::failed(format!("encoder 输出整形：{e}")))?;
        drop(enc_outputs);
        drop(encoder);

        let mut decoder = lock(&self.decoder)?;
        let mut ids: Vec<i64> = vec![MANGA_START_ID];
        for _ in 0..MANGA_MAX_STEPS {
            let ids_arr = Array2::from_shape_vec((1, ids.len()), ids.clone())
                .map_err(|e| EngineError::failed(format!("构造 input_ids：{e}")))?;
            let outputs = decoder
                .run(ort::inputs![
                    "input_ids" => ort::value::TensorRef::from_array_view(ids_arr.view())
                        .map_err(|e| EngineError::failed(format!("构造张量：{e}")))?,
                    "encoder_hidden_states" => ort::value::TensorRef::from_array_view(enc_hidden.view())
                        .map_err(|e| EngineError::failed(format!("构造张量：{e}")))?
                ])
                .map_err(|e| EngineError::failed(format!("manga-ocr decoder 推理：{e}")))?;
            let (lshape, logits) = outputs[0]
                .try_extract_tensor::<f32>()
                .map_err(|e| EngineError::failed(format!("decoder 输出：{e}")))?;
            let vocab_n = lshape[lshape.len() - 1] as usize;
            let last = &logits[logits.len() - vocab_n..];
            let next = last
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(i, _)| i as i64)
                .ok_or_else(|| EngineError::failed("logits 为空"))?;
            if next == MANGA_EOS_ID {
                break;
            }
            ids.push(next);
        }

        let text: String = ids[1..]
            .iter()
            .filter_map(|&id| self.vocab.get(id as usize))
            .filter(|t| !t.starts_with('[') && !t.starts_with('<'))
            .map(String::as_str)
            .collect::<String>()
            // 竖排列间全角空格对翻译是噪声
            .replace([' ', '　'], "");
        Ok(text)
    }
}

// ---------- PP-OCR 家族（CTC 解码，韩/英同构）----------

const PPOCR_H: u32 = 48; // 实测模型输入高（config 标 32 与实际不符，以 ONNX 为准）

pub struct PpOcrAdapter {
    session: Mutex<ort::session::Session>,
    dict: Vec<String>,
}

impl PpOcrAdapter {
    pub fn load(dir: &Path) -> Result<Self, EngineError> {
        for f in ["rec.onnx", "dict.txt"] {
            if !dir.join(f).exists() {
                let model = dir
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "ppocr".into());
                return Err(EngineError::need_model(model));
            }
        }
        let session = load_session(&dir.join("rec.onnx"))?;
        let dict: Vec<String> = std::fs::read_to_string(dir.join("dict.txt"))
            .map_err(|e| EngineError::failed(format!("读取 dict.txt：{e}")))?
            .lines()
            .map(|l| l.to_string())
            .collect();
        Ok(Self {
            session: Mutex::new(session),
            dict,
        })
    }
}

impl OcrEngine for PpOcrAdapter {
    fn recognize(
        &self,
        crop: &DynamicImage,
        _vertical: bool,
        _language: &str,
    ) -> Result<String, EngineError> {
        let (w, h) = crop.dimensions();
        let new_w = ((w as f32 * PPOCR_H as f32 / h as f32).round() as u32).max(1);
        let resized = crop.resize_exact(new_w, PPOCR_H, FilterType::Triangle);
        let mut tensor = Array4::<f32>::zeros((1, 3, PPOCR_H as usize, new_w as usize));
        for y in 0..PPOCR_H {
            for x in 0..new_w {
                let p = resized.get_pixel(x, y);
                for c in 0..3 {
                    tensor[[0, c, y as usize, x as usize]] = (p[c] as f32 / 255.0 - 0.5) / 0.5;
                }
            }
        }

        let mut session = lock(&self.session)?;
        let input_name = session
            .inputs()
            .first()
            .map(|i| i.name().to_string())
            .ok_or_else(|| EngineError::failed("PP-OCR 模型无输入"))?;
        let outputs = session
            .run(ort::inputs![
                input_name => ort::value::TensorRef::from_array_view(tensor.view())
                    .map_err(|e| EngineError::failed(format!("构造张量：{e}")))?
            ])
            .map_err(|e| EngineError::failed(format!("PP-OCR 推理：{e}")))?;
        let (shape, data) = outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| EngineError::failed(format!("PP-OCR 输出：{e}")))?;
        let (seq, classes) = (shape[1] as usize, shape[2] as usize);

        // CTC 贪心：逐步 argmax → 合并重复 → 去 blank(0)
        let mut prev: Option<usize> = None;
        let mut text = String::new();
        for t in 0..seq {
            let row = &data[t * classes..(t + 1) * classes];
            let idx = row
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(i, _)| i)
                .ok_or_else(|| EngineError::failed("logits 为空"))?;
            if idx != 0 && Some(idx) != prev {
                if let Some(ch) = self.dict.get(idx - 1) {
                    text.push_str(ch);
                }
            }
            prev = Some(idx);
        }
        Ok(text)
    }
}

// ---------- 公共小工具 ----------

fn load_session(path: &Path) -> Result<ort::session::Session, EngineError> {
    ort::session::Session::builder()
        .map_err(|e| EngineError::failed(format!("初始化 ONNX Runtime：{e}")))?
        .commit_from_file(path)
        .map_err(|e| EngineError::failed(format!("加载模型 {}：{e}", path.display())))
}

fn lock<'a>(
    m: &'a Mutex<ort::session::Session>,
) -> Result<std::sync::MutexGuard<'a, ort::session::Session>, EngineError> {
    m.lock()
        .map_err(|_| EngineError::failed("OCR 会话忙，请重试"))
}
