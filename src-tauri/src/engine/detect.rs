//! 检测阶段：RT-DETR 联合检测（文字块 + 气泡三类别）。
//! 真实实现演化自 spikes/rust-onnx 探针（模型 ogkalu/comic-text-and-bubble-detector）。
//!
//! 模型接口（探针已核验）：
//!   输入  images [1,3,640,640] f32（ImageNet 归一化，直接缩放）、
//!         orig_target_sizes [1,2] i64
//!   输出  labels [1,Q] i64、boxes [1,Q,4] f32（xyxy，原图坐标）、scores [1,Q] f32
//! 类别：0=bubble 1=text_bubble 2=text_free；DETR 无需 NMS。

use std::path::Path;
use std::sync::Mutex;

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};
use ndarray::Array4;
use serde::{Deserialize, Serialize};

use super::{Detection, Detector, EngineError};

/// 检测类别（与模型标签一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DetectKind {
    /// 气泡区域（供消字/嵌字）
    Bubble,
    /// 气泡内文字块
    TextBubble,
    /// 自由文字（气泡外：旁白、拟声词等）
    TextFree,
}

impl DetectKind {
    pub fn from_label(label: i64) -> Option<Self> {
        match label {
            0 => Some(Self::Bubble),
            1 => Some(Self::TextBubble),
            2 => Some(Self::TextFree),
            _ => None,
        }
    }
}

const INPUT: usize = 640;
const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];

/// RT-DETR ONNX 检测器。Session 常驻（加载约 0.5s，不能按页加载）。
pub struct RtDetrDetector {
    session: Mutex<ort::session::Session>,
    conf_threshold: f32,
}

impl RtDetrDetector {
    pub fn load(model_path: &Path) -> Result<Self, EngineError> {
        if !model_path.exists() {
            return Err(EngineError::need_model("detector.onnx"));
        }
        let session = ort::session::Session::builder()
            .map_err(|e| EngineError::failed(format!("初始化 ONNX Runtime：{e}")))?
            .commit_from_file(model_path)
            .map_err(|e| {
                EngineError::failed(format!("加载检测模型 {}：{e}", model_path.display()))
            })?;
        Ok(Self {
            session: Mutex::new(session),
            conf_threshold: 0.35,
        })
    }

    #[cfg(test)]
    pub fn with_threshold(mut self, threshold: f32) -> Self {
        self.conf_threshold = threshold;
        self
    }
}

fn preprocess(img: &DynamicImage) -> Array4<f32> {
    let resized = img.resize_exact(INPUT as u32, INPUT as u32, FilterType::Triangle);
    let mut tensor = Array4::<f32>::zeros((1, 3, INPUT, INPUT));
    for y in 0..INPUT as u32 {
        for x in 0..INPUT as u32 {
            let p = resized.get_pixel(x, y);
            for c in 0..3 {
                tensor[[0, c, y as usize, x as usize]] = (p[c] as f32 / 255.0 - MEAN[c]) / STD[c];
            }
        }
    }
    tensor
}

impl Detector for RtDetrDetector {
    fn detect(&self, img: &DynamicImage) -> Result<Vec<Detection>, EngineError> {
        let (orig_w, orig_h) = img.dimensions();
        let tensor = preprocess(img);
        let sizes = ndarray::array![[orig_w as i64, orig_h as i64]];

        let mut session = self
            .session
            .lock()
            .map_err(|_| EngineError::failed("检测器忙，请重试"))?;
        let outputs = session
            .run(ort::inputs![
                "images" => ort::value::TensorRef::from_array_view(tensor.view())
                    .map_err(|e| EngineError::failed(format!("构造输入：{e}")))?,
                "orig_target_sizes" => ort::value::TensorRef::from_array_view(sizes.view())
                    .map_err(|e| EngineError::failed(format!("构造输入：{e}")))?
            ])
            .map_err(|e| EngineError::failed(format!("检测推理失败：{e}")))?;

        let (_, labels) = outputs[0]
            .try_extract_tensor::<i64>()
            .map_err(|e| EngineError::failed(format!("解析检测输出：{e}")))?;
        let (_, boxes) = outputs[1]
            .try_extract_tensor::<f32>()
            .map_err(|e| EngineError::failed(format!("解析检测输出：{e}")))?;
        let (_, scores) = outputs[2]
            .try_extract_tensor::<f32>()
            .map_err(|e| EngineError::failed(format!("解析检测输出：{e}")))?;

        let mut detections = Vec::new();
        for (idx, (&label, &score)) in labels.iter().zip(scores.iter()).enumerate() {
            if score < self.conf_threshold {
                continue;
            }
            let Some(kind) = DetectKind::from_label(label) else {
                continue;
            };
            let b = &boxes[idx * 4..idx * 4 + 4];
            detections.push(Detection {
                kind,
                confidence: score,
                rect: [
                    b[0].clamp(0.0, orig_w as f32),
                    b[1].clamp(0.0, orig_h as f32),
                    b[2].clamp(0.0, orig_w as f32),
                    b[3].clamp(0.0, orig_h as f32),
                ],
            });
        }
        Ok(detections)
    }
}
