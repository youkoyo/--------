//! SQLite 仓库测试：五表迁移、去重语义、重启持久化。

use localmanga_reader_lib::database::{
    ApiProtocol, Database, NewComic, NewPageTranslation, TranslationSettings,
};

fn open_temp() -> (tempfile::TempDir, Database) {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(&dir.path().join("library.db")).unwrap();
    (dir, db)
}

fn sample_comic(title: &str, source_path: &str) -> NewComic {
    NewComic {
        title: title.to_string(),
        source_path: source_path.to_string(),
        source_kind: "folder".to_string(),
        page_count: 3,
        cover_path: format!("{source_path}/page-1.jpg"),
    }
}

#[test]
fn 插入作品后可列出() {
    let (_dir, mut db) = open_temp();
    let comic = db
        .upsert_comic(&sample_comic("测试漫画", "D:/manga/a"))
        .unwrap();
    assert!(!comic.id.is_empty());
    let comics = db.list_comics().unwrap();
    assert_eq!(comics.len(), 1);
    assert_eq!(comics[0].title, "测试漫画");
}

#[test]
fn 相同source_path重复导入更新同一作品() {
    let (_dir, mut db) = open_temp();
    let first = db
        .upsert_comic(&sample_comic("旧标题", "D:/manga/a"))
        .unwrap();
    let mut updated = sample_comic("新标题", "D:/manga/a");
    updated.page_count = 10;
    let second = db.upsert_comic(&updated).unwrap();
    assert_eq!(first.id, second.id);
    assert_eq!(second.title, "新标题");
    assert_eq!(db.list_comics().unwrap().len(), 1);
}

#[test]
fn 重启后数据仍在() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.db");
    let id;
    {
        let mut db = Database::open(&path).unwrap();
        id = db
            .upsert_comic(&sample_comic("测试漫画", "D:/manga/a"))
            .unwrap()
            .id;
        db.replace_pages(
            &id,
            &[
                "D:/manga/a/page-1.jpg".into(),
                "D:/manga/a/page-2.jpg".into(),
            ],
        )
        .unwrap();
        db.save_progress(&id, 1, 0.5).unwrap();
        db.upsert_glossary(&id, "ルフィ", "路飞").unwrap();
    }
    {
        let db = Database::open(&path).unwrap();
        assert_eq!(db.list_comics().unwrap().len(), 1);
        assert_eq!(db.list_pages(&id).unwrap().len(), 2);
        let progress = db.get_progress(&id).unwrap().unwrap();
        assert_eq!(progress.page_index, 1);
        assert!((progress.scroll_ratio - 0.5).abs() < 1e-6);
        let glossary = db.list_glossary(&id).unwrap();
        assert_eq!(glossary.len(), 1);
        assert_eq!(glossary[0].target, "路飞");
    }
}

#[test]
fn 术语表同作品同source去重更新() {
    let (_dir, mut db) = open_temp();
    let comic = db
        .upsert_comic(&sample_comic("测试漫画", "D:/manga/a"))
        .unwrap();
    db.upsert_glossary(&comic.id, "ルフィ", "路飞").unwrap();
    db.upsert_glossary(&comic.id, "ルフィ", "鲁夫").unwrap();
    let glossary = db.list_glossary(&comic.id).unwrap();
    assert_eq!(glossary.len(), 1);
    assert_eq!(glossary[0].target, "鲁夫");
}

#[test]
fn replace_pages原子替换页列表() {
    let (_dir, mut db) = open_temp();
    let comic = db
        .upsert_comic(&sample_comic("测试漫画", "D:/manga/a"))
        .unwrap();
    db.replace_pages(&comic.id, &["p1".into(), "p2".into(), "p3".into()])
        .unwrap();
    db.replace_pages(&comic.id, &["n1".into()]).unwrap();
    let pages = db.list_pages(&comic.id).unwrap();
    assert_eq!(pages, vec!["n1".to_string()]);
}

#[test]
fn import_comic事务原子写入作品与页列表() {
    let (_dir, mut db) = open_temp();
    let comic = db
        .import_comic(
            &sample_comic("测试漫画", "D:/manga/a"),
            &["p1".into(), "p2".into()],
        )
        .unwrap();
    assert_eq!(db.list_pages(&comic.id).unwrap().len(), 2);
    // 重复导入：更新同一作品并替换页列表
    let again = db
        .import_comic(&sample_comic("测试漫画", "D:/manga/a"), &["n1".into()])
        .unwrap();
    assert_eq!(again.id, comic.id);
    assert_eq!(db.list_comics().unwrap().len(), 1);
    assert_eq!(db.list_pages(&comic.id).unwrap(), vec!["n1".to_string()]);
}

#[test]
fn 缓存表可按内容哈希读写() {
    let (_dir, db) = open_temp();
    db.cache_set("hash-1", "ocr", "{\"boxes\":[]}").unwrap();
    assert_eq!(
        db.cache_get("hash-1").unwrap(),
        Some("{\"boxes\":[]}".to_string())
    );
    assert_eq!(db.cache_get("hash-不存在").unwrap(), None);
}

#[test]
fn 页级校对按漫画页和文本框更新而不会覆盖其他框() {
    let (_dir, mut db) = open_temp();
    let comic = db
        .upsert_comic(&sample_comic("测试漫画", "D:/manga/a"))
        .unwrap();

    db.upsert_page_correction(&comic.id, 2, "box-1", "原文 A", "译文 A")
        .unwrap();
    db.upsert_page_correction(&comic.id, 2, "box-2", "原文 B", "译文 B")
        .unwrap();
    db.upsert_page_correction(&comic.id, 2, "box-1", "原文 A", "修订译文")
        .unwrap();

    let rows = db.list_page_corrections(&comic.id, 2).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows.iter()
            .find(|row| row.box_id == "box-1")
            .unwrap()
            .target,
        "修订译文"
    );
    assert_eq!(
        rows.iter()
            .find(|row| row.box_id == "box-2")
            .unwrap()
            .target,
        "译文 B"
    );
}

#[test]
fn 翻译设置仅保存非敏感字段并可更新() {
    let (_dir, db) = open_temp();
    assert_eq!(db.get_translation_settings().unwrap(), None);

    db.save_translation_settings(&TranslationSettings {
        base_url: "https://api.example.test/v1".into(),
        model: "gpt-test".into(),
        protocol: ApiProtocol::ChatCompletions,
        auto_translate: true,
    })
    .unwrap();

    let settings = db.get_translation_settings().unwrap().unwrap();
    assert_eq!(settings.base_url, "https://api.example.test/v1");
    assert_eq!(settings.model, "gpt-test");
    assert_eq!(settings.protocol, ApiProtocol::ChatCompletions);
    assert!(settings.auto_translate);
}

#[test]
fn 页级机器译文更新同一文本框并保留_ocr_原文用于新鲜度判断() {
    let (_dir, mut db) = open_temp();
    let comic = db
        .upsert_comic(&sample_comic("测试漫画", "D:/manga/a"))
        .unwrap();

    let translation = |source: &str, target: &str| NewPageTranslation {
        comic_id: comic.id.clone(),
        page_index: 2,
        box_id: "box-1".into(),
        ocr_source: source.into(),
        target: target.into(),
        source_language: "ja".into(),
        target_language: "zh-Hans".into(),
        provider_model: "gpt-test".into(),
        latency_ms: 320,
        input_tokens: Some(12),
        output_tokens: Some(8),
    };
    db.upsert_page_translations(&[translation("旧原文", "旧译文")])
        .unwrap();
    db.upsert_page_translations(&[translation("新原文", "新译文")])
        .unwrap();

    let rows = db.list_page_translations(&comic.id, 2).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].ocr_source, "新原文");
    assert_eq!(rows[0].target, "新译文");
    assert_ne!(rows[0].ocr_source, "旧原文");
    assert_eq!(rows[0].input_tokens, Some(12));
}
