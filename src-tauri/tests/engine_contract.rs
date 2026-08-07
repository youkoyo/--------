//! 引擎管线契约测试：一次 analyze_page 只产生一次结果；缺模型为可恢复状态。
//! 各阶段注入伪实现，不依赖真实模型文件。

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use localmanga_reader_lib::engine::detect::DetectKind;
use localmanga_reader_lib::engine::reading_order::order_boxes;
use localmanga_reader_lib::engine::{
    Detection, Detector, EngineError, OcrBox, OcrEngine, OcrRequest, Pipeline, Segmenter,
    TextRegion,
};

struct FakeDetector(Vec<Detection>);
impl Detector for FakeDetector {
    fn detect(&self, _img: &image::DynamicImage) -> Result<Vec<Detection>, EngineError> {
        Ok(self.0.clone())
    }
}

struct FakeSegmenter {
    vertical: bool,
    lines: Vec<[f32; 4]>,
}
impl Segmenter for FakeSegmenter {
    fn analyze(&self, _crop: &image::DynamicImage) -> Result<TextRegion, EngineError> {
        Ok(TextRegion {
            vertical: self.vertical,
            lines: self.lines.clone(),
        })
    }
}

struct FakeOcr {
    calls: Arc<AtomicUsize>,
    fail_with: Option<EngineError>,
}
impl OcrEngine for FakeOcr {
    fn recognize(
        &self,
        _crop: &image::DynamicImage,
        _vertical: bool,
        language: &str,
    ) -> Result<String, EngineError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some(err) = &self.fail_with {
            return Err(err.clone());
        }
        Ok(format!("文本-{}", language))
    }
}

fn det(kind: DetectKind, rect: [f32; 4]) -> Detection {
    Detection {
        kind,
        rect,
        confidence: 0.9,
    }
}

fn write_test_image(dir: &tempfile::TempDir) -> String {
    let img = image::RgbImage::from_fn(400, 300, |_, _| image::Rgb([255, 255, 255]));
    let path = dir.path().join("page.png");
    img.save(&path).unwrap();
    path.display().to_string()
}

fn request(page_path: &str, lang: &str) -> OcrRequest {
    OcrRequest {
        page_path: page_path.to_string(),
        languages: vec![lang.to_string()],
        request_id: "req-1".to_string(),
    }
}

fn make_box(id: &str, x0: f32, y0: f32, x1: f32, y1: f32) -> OcrBox {
    OcrBox {
        id: id.to_string(),
        text: String::new(),
        polygon: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
        confidence: 0.9,
        language: "ja".to_string(),
        vertical: true,
        bubble_id: None,
    }
}

#[test]
fn 一次请求产生一次完整结果且每框只识别一次() {
    let dir = tempfile::tempdir().unwrap();
    let page = write_test_image(&dir);
    let calls = Arc::new(AtomicUsize::new(0));
    let pipeline = Pipeline {
        detector: FakeDetector(vec![
            det(DetectKind::Bubble, [40.0, 20.0, 180.0, 140.0]),
            det(DetectKind::TextBubble, [60.0, 40.0, 160.0, 120.0]),
            det(DetectKind::TextFree, [200.0, 160.0, 380.0, 220.0]),
            det(DetectKind::TextBubble, [220.0, 20.0, 360.0, 100.0]),
        ]),
        segmenter: FakeSegmenter {
            vertical: true,
            lines: vec![],
        },
        ocr: FakeOcr {
            calls: calls.clone(),
            fail_with: None,
        },
    };

    let result = pipeline.analyze_page(&request(&page, "ja")).unwrap();

    assert_eq!((result.width, result.height), (400, 300));
    // 3 个文字框、1 个气泡区域；每个文字框恰好一次 OCR
    assert_eq!(result.boxes.len(), 3);
    assert_eq!(result.bubble_regions.len(), 1);
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    // 阅读顺序覆盖全部框 id，无重复
    let mut order = result.reading_order.clone();
    order.sort();
    let mut ids: Vec<String> = result.boxes.iter().map(|b| b.id.clone()).collect();
    ids.sort();
    assert_eq!(order, ids);
    // 文本来自 OCR 适配器；竖排判定进入结果
    assert!(result.boxes.iter().all(|b| b.text == "文本-ja"));
    assert!(result.boxes.iter().all(|b| b.vertical));
    // 气泡内文字带 bubble_id，自由文字不带
    let bubble_texts = result
        .boxes
        .iter()
        .filter(|b| b.bubble_id.is_some())
        .count();
    assert_eq!(bubble_texts, 2);
}

#[test]
fn 缺少模型返回可恢复的_need_model而不是panic() {
    let dir = tempfile::tempdir().unwrap();
    let page = write_test_image(&dir);
    let pipeline = Pipeline {
        detector: FakeDetector(vec![det(DetectKind::TextBubble, [10.0, 10.0, 100.0, 80.0])]),
        segmenter: FakeSegmenter {
            vertical: false,
            lines: vec![],
        },
        ocr: FakeOcr {
            calls: Arc::new(AtomicUsize::new(0)),
            fail_with: Some(EngineError::need_model("manga-ocr")),
        },
    };

    let err = pipeline.analyze_page(&request(&page, "ja")).unwrap_err();
    match err {
        EngineError::NeedModel { model, message } => {
            assert_eq!(model, "manga-ocr");
            assert!(message.contains("需要下载本地 OCR 模型"));
        }
        other => panic!("应为 NeedModel，实际 {other:?}"),
    }
}

#[test]
fn 页面文件不存在返回失败而非panic() {
    let pipeline = Pipeline {
        detector: FakeDetector(vec![]),
        segmenter: FakeSegmenter {
            vertical: false,
            lines: vec![],
        },
        ocr: FakeOcr {
            calls: Arc::new(AtomicUsize::new(0)),
            fail_with: None,
        },
    };
    let err = pipeline
        .analyze_page(&request("C:/不存在的/page.png", "ja"))
        .unwrap_err();
    assert!(matches!(err, EngineError::Failed { .. }));
}

#[test]
fn 日文阅读顺序行内从右到左() {
    // 两个框同一行带：右侧框应先读
    let left = make_box("L", 10.0, 10.0, 100.0, 60.0);
    let right = make_box("R", 300.0, 10.0, 390.0, 60.0);
    let order = order_boxes(&[left, right], "ja");
    assert_eq!(order, vec!["R", "L"]);
}

#[test]
fn 英文阅读顺序行内从左到右且行带从上到下() {
    let top = make_box("T", 10.0, 10.0, 100.0, 60.0);
    let bottom_right = make_box("BR", 300.0, 200.0, 390.0, 260.0);
    let bottom_left = make_box("BL", 10.0, 200.0, 100.0, 260.0);
    let order = order_boxes(&[bottom_right, top, bottom_left], "en");
    assert_eq!(order, vec!["T", "BL", "BR"]);
}

#[test]
fn 多行文本块逐行识别并合并断句() {
    let dir = tempfile::tempdir().unwrap();
    let page = write_test_image(&dir);
    let calls = Arc::new(AtomicUsize::new(0));
    let pipeline = Pipeline {
        detector: FakeDetector(vec![det(
            DetectKind::TextBubble,
            [10.0, 10.0, 200.0, 150.0],
        )]),
        // 横排三行：分行器给出三个行框
        segmenter: FakeSegmenter {
            vertical: false,
            lines: vec![
                [0.0, 0.0, 190.0, 40.0],
                [0.0, 50.0, 190.0, 90.0],
                [0.0, 100.0, 190.0, 140.0],
            ],
        },
        ocr: FakeOcr {
            calls: calls.clone(),
            fail_with: None,
        },
    };

    let result = pipeline.analyze_page(&request(&page, "ko")).unwrap();

    assert_eq!(result.boxes.len(), 1);
    assert_eq!(calls.load(Ordering::SeqCst), 3, "每行一次 OCR");
    assert_eq!(result.boxes[0].text, "文本-ko\n文本-ko\n文本-ko");
}

#[test]
fn 日文整块识别即使分行器给出行框也不拆分() {
    let dir = tempfile::tempdir().unwrap();
    let page = write_test_image(&dir);
    let calls = Arc::new(AtomicUsize::new(0));
    let pipeline = Pipeline {
        detector: FakeDetector(vec![det(
            DetectKind::TextBubble,
            [10.0, 10.0, 200.0, 150.0],
        )]),
        segmenter: FakeSegmenter {
            vertical: true,
            lines: vec![[0.0, 0.0, 190.0, 40.0], [0.0, 50.0, 190.0, 90.0]],
        },
        ocr: FakeOcr {
            calls: calls.clone(),
            fail_with: None,
        },
    };

    let result = pipeline.analyze_page(&request(&page, "ja")).unwrap();

    assert_eq!(calls.load(Ordering::SeqCst), 1, "manga-ocr 吃整块");
    assert_eq!(result.boxes[0].text, "文本-ja");
    assert!(result.boxes[0].vertical);
}
