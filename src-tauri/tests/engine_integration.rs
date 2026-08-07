//! 引擎集成测试：真实模型 + 三语 fixture 页面 + SQLite 缓存。
//! 模型缺失（CI/新机器未下载）时自动跳过，不视为失败。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use localmanga_reader_lib::database::Database;
use localmanga_reader_lib::engine::detect::RtDetrDetector;
use localmanga_reader_lib::engine::ocr::AdapterOcr;
use localmanga_reader_lib::engine::segment::HeuristicSegmenter;
use localmanga_reader_lib::engine::tasks::{content_hash, Scheduler, SqliteCache, TaskOutcome};
use localmanga_reader_lib::engine::{EngineError, OcrRequest, PageAnalysis, Pipeline};

fn models_dir() -> PathBuf {
    PathBuf::from("../spikes/models")
}

fn fixtures_dir() -> PathBuf {
    PathBuf::from("../spikes/fixtures/pages")
}

fn models_available() -> bool {
    let m = models_dir();
    m.join("detector.onnx").exists()
        && m.join("manga-ocr/encoder_model.onnx").exists()
        && m.join("korean-rec/rec.onnx").exists()
        && m.join("english-rec/rec.onnx").exists()
}

fn build_pipeline() -> Option<Pipeline<RtDetrDetector, HeuristicSegmenter, AdapterOcr>> {
    if !models_available() {
        eprintln!("跳过集成测试：模型未下载（spikes/models）");
        return None;
    }
    let detector = RtDetrDetector::load(&models_dir().join("detector.onnx")).ok()?;
    Some(Pipeline {
        detector,
        segmenter: HeuristicSegmenter,
        ocr: AdapterOcr::new(models_dir()),
    })
}

fn analyze(
    pipeline: &Pipeline<RtDetrDetector, HeuristicSegmenter, AdapterOcr>,
    page: &str,
    lang: &str,
) -> PageAnalysis {
    pipeline
        .analyze_page(&OcrRequest {
            page_path: fixtures_dir().join(page).display().to_string(),
            languages: vec![lang.to_string()],
            request_id: format!("it-{page}"),
        })
        .unwrap_or_else(|e| panic!("{page} 分析失败：{e}"))
}

fn joined_text(a: &PageAnalysis) -> String {
    a.boxes
        .iter()
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn 竖排日文页面端到端() {
    let Some(pipeline) = build_pipeline() else {
        return;
    };
    let a = analyze(&pipeline, "ja-vertical.png", "ja");

    assert!(!a.boxes.is_empty(), "应检出文字框");
    assert!(a.boxes.iter().any(|b| b.vertical), "应有竖排框");
    let text = joined_text(&a);
    assert!(
        text.contains("先輩") || text.contains("早く"),
        "日文 OCR 文本应含气泡 1 内容，实际：{text}"
    );
    // 日漫右上起读：首个框的中心 x 应在页面右半（气泡 1 在右上）
    let first_id = &a.reading_order[0];
    let first = a.boxes.iter().find(|b| &b.id == first_id).unwrap();
    let cx = (first.polygon[0][0] + first.polygon[1][0]) / 2.0;
    assert!(cx > 800.0, "首读框应在右侧，cx={cx}");
    assert!(!a.bubble_regions.is_empty(), "应检出气泡区域");
}

#[test]
fn 英文页面端到端() {
    let Some(pipeline) = build_pipeline() else {
        return;
    };
    let a = analyze(&pipeline, "en-horizontal.png", "en");

    assert!(!a.boxes.is_empty());
    assert!(a.boxes.iter().all(|b| !b.vertical), "英文不应判竖排");
    let text = joined_text(&a).to_lowercase();
    assert!(
        text.contains("time") || text.contains("gate"),
        "英文 OCR 文本应含气泡内容，实际：{text}"
    );
}

#[test]
fn 韩文页面端到端() {
    let Some(pipeline) = build_pipeline() else {
        return;
    };
    let a = analyze(&pipeline, "ko-horizontal.png", "ko");

    assert!(!a.boxes.is_empty());
    let text = joined_text(&a);
    assert!(
        text.contains("지금") || text.contains("알겠"),
        "韩文 OCR 文本应含气泡内容，实际：{text}"
    );
}

#[test]
fn 分析结果写入sqlite缓存且再次请求命中() {
    let Some(pipeline) = build_pipeline() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let db = Arc::new(Mutex::new(
        Database::open(&dir.path().join("t.db")).unwrap(),
    ));
    let scheduler = Scheduler::new(Arc::new(pipeline), Arc::new(SqliteCache(db.clone())));

    let page = fixtures_dir().join("ko-horizontal.png");
    let bytes = std::fs::read(&page).unwrap();
    let key = content_hash(&bytes);
    let req = OcrRequest {
        page_path: page.display().to_string(),
        languages: vec!["ko".to_string()],
        request_id: "it-cache".to_string(),
    };

    let first = scheduler.run_next();
    assert!(first.is_none(), "队列应为空");
    scheduler.submit(req.clone(), key.clone(), 0);
    let outcome = scheduler.run_next().unwrap();
    assert!(
        matches!(outcome, TaskOutcome::Analyzed { .. }),
        "首次应实际分析"
    );

    // 第二次提交同 key：命中 SQLite 缓存，不再分析
    scheduler.submit(req, key.clone(), 0);
    let outcome = scheduler.run_next().unwrap();
    match outcome {
        TaskOutcome::Cached { analysis, .. } => {
            assert!(!analysis.boxes.is_empty(), "缓存结果应含文字框");
        }
        _ => panic!("第二次应命中缓存"),
    }
}
