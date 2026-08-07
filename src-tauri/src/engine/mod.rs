//! OCR 引擎：四段式管线（检测 → 分割/竖排判定 → 分行 OCR → 阅读顺序）。
//!
//! 管线各阶段以 trait 注入，契约测试用伪实现，生产用 ONNX 实现。
//! 真实模型代码演化自 spikes/rust-onnx（检测）与 spikes/model-conversion/rust-verify（OCR）。

pub mod detect;
pub mod download;
pub mod ocr;
pub mod reading_order;
pub mod segment;
pub mod tasks;

use serde::{Deserialize, Serialize};

/// 引擎错误：缺少模型是可恢复状态（触发下载后重试），其余为失败。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EngineError {
    #[serde(rename = "need_model")]
    NeedModel {
        model: String,
        message: String,
    },
    Cancelled,
    Failed {
        message: String,
    },
}

impl EngineError {
    pub fn failed(message: impl Into<String>) -> Self {
        Self::Failed {
            message: message.into(),
        }
    }
    pub fn need_model(model: impl Into<String>) -> Self {
        let model = model.into();
        Self::NeedModel {
            message: format!("需要下载本地 OCR 模型：{model}"),
            model,
        }
    }
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NeedModel { message, .. } | Self::Failed { message } => f.write_str(message),
            Self::Cancelled => f.write_str("任务已取消"),
        }
    }
}

impl std::error::Error for EngineError {}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrRequest {
    pub page_path: String,
    pub languages: Vec<String>,
    pub request_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OcrBox {
    pub id: String,
    pub text: String,
    pub polygon: Vec<[f32; 2]>,
    pub confidence: f32,
    pub language: String,
    pub vertical: bool,
    pub bubble_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PageAnalysis {
    pub width: u32,
    pub height: u32,
    pub boxes: Vec<OcrBox>,
    /// 按阅读顺序排列的 box id
    pub reading_order: Vec<String>,
    /// 气泡区域多边形（供消字与嵌字使用）
    pub bubble_regions: Vec<Vec<[f32; 2]>>,
}

/// 检测阶段输出（detect.rs 内部表示，pipeline 组装 OcrBox 前使用）。
#[derive(Debug, Clone)]
pub struct Detection {
    pub kind: detect::DetectKind,
    pub rect: [f32; 4], // x0, y0, x1, y1
    pub confidence: f32,
}

/// 分割/竖排判定阶段输出。
#[derive(Debug, Clone)]
pub struct TextRegion {
    pub vertical: bool,
    /// 横排文本的行框（相对裁剪坐标）；竖排或单行为空（整块识别）
    pub lines: Vec<[f32; 4]>,
}

/// 检测器：整页 → 检测列表。
pub trait Detector: Send + Sync {
    fn detect(&self, image: &image::DynamicImage) -> Result<Vec<Detection>, EngineError>;
}

/// OCR 引擎：文字裁剪 → 文本。language 为 BCP-47 简码（ja/ko/en）。
pub trait OcrEngine: Send + Sync {
    fn recognize(
        &self,
        crop: &image::DynamicImage,
        vertical: bool,
        language: &str,
    ) -> Result<String, EngineError>;
}

/// 分割器：文字裁剪 → 竖排判定（掩码提取在 Task 9 消字时扩展）。
pub trait Segmenter: Send + Sync {
    fn analyze(&self, crop: &image::DynamicImage) -> Result<TextRegion, EngineError>;
}

/// 四段式管线。泛型参数为各阶段实现；契约测试注入伪实现。
pub struct Pipeline<D: Detector, S: Segmenter, O: OcrEngine> {
    pub detector: D,
    pub segmenter: S,
    pub ocr: O,
}

impl<D: Detector, S: Segmenter, O: OcrEngine> Pipeline<D, S, O> {
    /// 一次请求只产生一次成功或错误结果；不写缓存（缓存由 tasks.rs 队列层负责）。
    pub fn analyze_page(&self, request: &OcrRequest) -> Result<PageAnalysis, EngineError> {
        let img = image::open(&request.page_path)
            .map_err(|e| EngineError::failed(format!("无法打开页面 {}：{e}", request.page_path)))?;
        let (width, height) = (img.width(), img.height());
        let detections = self.detector.detect(&img)?;

        let mut boxes: Vec<OcrBox> = Vec::new();
        let mut bubble_regions: Vec<Vec<[f32; 2]>> = Vec::new();
        let language = request
            .languages
            .first()
            .cloned()
            .unwrap_or_else(|| "ja".into());

        for det in &detections {
            let [x0, y0, x1, y1] = det.rect;
            match det.kind {
                detect::DetectKind::Bubble => {
                    bubble_regions.push(rect_to_polygon(det.rect));
                }
                detect::DetectKind::TextBubble | detect::DetectKind::TextFree => {
                    let crop = crop_image(&img, det.rect)?;
                    let region = self.segmenter.analyze(&crop)?;
                    // 日文（manga-ocr）整块识别；英/韩（PP-OCR 单行识别器）逐行识别后合并断句
                    let text = if language == "ja" || region.lines.len() <= 1 {
                        self.ocr.recognize(&crop, region.vertical, &language)?
                    } else {
                        let mut parts: Vec<String> = Vec::with_capacity(region.lines.len());
                        for line_rect in &region.lines {
                            let line_crop = crop_image(&crop, *line_rect)?;
                            let line = self.ocr.recognize(&line_crop, false, &language)?;
                            if !line.trim().is_empty() {
                                parts.push(line);
                            }
                        }
                        parts.join("\n")
                    };
                    boxes.push(OcrBox {
                        id: format!("{}-b{}", request.request_id, boxes.len()),
                        text,
                        polygon: rect_to_polygon(det.rect),
                        confidence: det.confidence,
                        language: language.clone(),
                        vertical: region.vertical,
                        bubble_id: if det.kind == detect::DetectKind::TextBubble {
                            Some(format!("{}-bubble", request.request_id))
                        } else {
                            None
                        },
                    });
                    let _ = (x0, y0, x1, y1);
                }
            }
        }

        let reading_order = reading_order::order_boxes(&boxes, &language);
        Ok(PageAnalysis {
            width,
            height,
            boxes,
            reading_order,
            bubble_regions,
        })
    }
}

pub fn rect_to_polygon(rect: [f32; 4]) -> Vec<[f32; 2]> {
    let [x0, y0, x1, y1] = rect;
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

fn crop_image(
    img: &image::DynamicImage,
    rect: [f32; 4],
) -> Result<image::DynamicImage, EngineError> {
    let [x0, y0, x1, y1] = rect;
    let (w, h) = (img.width(), img.height());
    let cx0 = (x0.max(0.0) as u32).min(w);
    let cy0 = (y0.max(0.0) as u32).min(h);
    let cx1 = (x1.max(0.0) as u32).min(w);
    let cy1 = (y1.max(0.0) as u32).min(h);
    if cx1 <= cx0 || cy1 <= cy0 {
        return Err(EngineError::failed(format!("检测框越界：{rect:?}")));
    }
    Ok(img.crop_imm(cx0, cy0, cx1 - cx0, cy1 - cy0))
}
