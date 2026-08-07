use localmanga_reader_lib::database::{Database, NewComic};
use localmanga_reader_lib::engine::tasks::content_hash;
use localmanga_reader_lib::engine::PageAnalysis;
use localmanga_reader_lib::translation::{analyze_page, get_page_analysis, PageAnalysisState};

struct Fixture {
    _dir: tempfile::TempDir,
    db: Database,
    comic_id: String,
    models_dir: std::path::PathBuf,
}

fn fixture_with_one_page() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let page = dir.path().join("page.png");
    image::RgbImage::from_pixel(16, 12, image::Rgb([255, 255, 255]))
        .save(&page)
        .unwrap();
    let mut db = Database::open(&dir.path().join("library.db")).unwrap();
    let comic = db
        .import_comic(
            &NewComic {
                title: "测试漫画".into(),
                source_path: "D:/fixture".into(),
                source_kind: "folder".into(),
                page_count: 1,
                cover_path: page.display().to_string(),
            },
            &[page.display().to_string()],
        )
        .unwrap();
    let models_dir = dir.path().join("models");
    Fixture {
        _dir: dir,
        db,
        comic_id: comic.id,
        models_dir,
    }
}

#[test]
fn 缓存缺失时为空闲而缺模型时返回可恢复状态() {
    let fixture = fixture_with_one_page();
    assert!(matches!(
        get_page_analysis(&fixture.db, &fixture.comic_id, 0).unwrap(),
        PageAnalysisState::Idle
    ));

    let result =
        analyze_page(&fixture.db, &fixture.models_dir, &fixture.comic_id, 0, "ja").unwrap();
    assert!(matches!(
        result,
        PageAnalysisState::NeedsModel { model, .. } if model == "detector.onnx"
    ));
}

#[test]
fn 已缓存的页面分析直接返回而不需要本地模型() {
    let fixture = fixture_with_one_page();
    let page = fixture.db.page_path(&fixture.comic_id, 0).unwrap();
    let hash = content_hash(&std::fs::read(page).unwrap());
    fixture
        .db
        .cache_set(
            &hash,
            "ocr",
            &serde_json::to_string(&PageAnalysis {
                width: 16,
                height: 12,
                boxes: vec![],
                reading_order: vec![],
                bubble_regions: vec![],
            })
            .unwrap(),
        )
        .unwrap();

    assert!(matches!(
        get_page_analysis(&fixture.db, &fixture.comic_id, 0).unwrap(),
        PageAnalysisState::Ready { analysis } if analysis.width == 16 && analysis.height == 12
    ));
}
