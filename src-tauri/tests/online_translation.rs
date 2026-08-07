use std::sync::{Arc, Mutex};

use localmanga_reader_lib::compatible_api::{CompatibleApiClient, HttpResponse, HttpTransport};
use localmanga_reader_lib::credentials::CredentialStore;
use localmanga_reader_lib::database::{ApiProtocol, Database, NewComic, TranslationSettings};
use localmanga_reader_lib::engine::tasks::content_hash;
use localmanga_reader_lib::engine::{OcrBox, PageAnalysis};
use localmanga_reader_lib::import::AppError;
use localmanga_reader_lib::online_translation::translate_page;
use localmanga_reader_lib::{
    apply_translation_settings, translation_settings_dto, SaveTranslationSettingsInput,
};
use serde_json::Value;

struct MemoryCredentials(Option<String>);

impl CredentialStore for MemoryCredentials {
    fn api_key(&self) -> Result<Option<String>, AppError> {
        Ok(self.0.clone())
    }
    fn save_api_key(&self, _: &str) -> Result<(), AppError> {
        unreachable!()
    }
    fn clear_api_key(&self) -> Result<(), AppError> {
        unreachable!()
    }
}

struct UpdatingCredentials(Mutex<Option<String>>);

impl CredentialStore for UpdatingCredentials {
    fn api_key(&self) -> Result<Option<String>, AppError> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn save_api_key(&self, value: &str) -> Result<(), AppError> {
        *self.0.lock().unwrap() = Some(value.into());
        Ok(())
    }
    fn clear_api_key(&self) -> Result<(), AppError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

struct FakeTransport {
    calls: Mutex<Vec<Option<Value>>>,
}

impl HttpTransport for FakeTransport {
    fn send(
        &self,
        _: &str,
        _: &str,
        _: &str,
        body: Option<&Value>,
    ) -> Result<HttpResponse, AppError> {
        self.calls.lock().unwrap().push(body.cloned());
        Ok(HttpResponse {
            status: 200,
            body: r#"{"model":"gpt-5","choices":[{"message":{"content":"{\"translations\":[{\"id\":\"box-1\",\"target\":\"你好\"}]}"}}],"usage":{"prompt_tokens":12,"completion_tokens":8}}"#.into(),
        })
    }
}

struct Fixture {
    _dir: tempfile::TempDir,
    db: Database,
    comic_id: String,
}

fn fixture_with_cached_ocr() -> Fixture {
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
    let hash = content_hash(&std::fs::read(&page).unwrap());
    db.cache_set(
        &hash,
        "ocr",
        &serde_json::to_string(&PageAnalysis {
            width: 16,
            height: 12,
            boxes: vec![OcrBox {
                id: "box-1".into(),
                text: "こんにちは".into(),
                polygon: vec![],
                confidence: 0.9,
                language: "ja".into(),
                vertical: true,
                bubble_id: None,
            }],
            reading_order: vec!["box-1".into()],
            bubble_regions: vec![],
        })
        .unwrap(),
    )
    .unwrap();
    db.upsert_glossary(&comic.id, "ルフィ", "路飞").unwrap();
    db.save_translation_settings(&TranslationSettings {
        base_url: "https://example.test/v1".into(),
        model: "configured-model".into(),
        protocol: ApiProtocol::ChatCompletions,
        auto_translate: true,
    })
    .unwrap();
    Fixture {
        _dir: dir,
        db,
        comic_id: comic.id,
    }
}

#[test]
fn 已缓存_ocr_文本和术语表被翻译并保存为机器译文() {
    let mut fixture = fixture_with_cached_ocr();
    let transport = Arc::new(FakeTransport {
        calls: Mutex::new(vec![]),
    });
    let client = CompatibleApiClient::new(transport.clone());

    let result = translate_page(
        &mut fixture.db,
        &MemoryCredentials(Some("test-key".into())),
        &client,
        &fixture.comic_id,
        0,
        "ja",
        "zh-Hans",
    )
    .unwrap();

    assert_eq!(result.model, "gpt-5");
    assert_eq!(result.input_tokens, Some(12));
    assert_eq!(
        fixture
            .db
            .list_page_translations(&fixture.comic_id, 0)
            .unwrap()[0]
            .target,
        "你好"
    );
    let body = transport.calls.lock().unwrap()[0]
        .as_ref()
        .unwrap()
        .to_string();
    assert!(body.contains("こんにちは"));
    assert!(body.contains("路飞"));
    assert!(!body.contains("page.png"));
    assert!(!body.contains("test-key"));
}

#[test]
fn 缺少密钥时保留本地_ocr_并提示前往设置() {
    let mut fixture = fixture_with_cached_ocr();
    let client = CompatibleApiClient::new(Arc::new(FakeTransport {
        calls: Mutex::new(vec![]),
    }));

    let error = translate_page(
        &mut fixture.db,
        &MemoryCredentials(None),
        &client,
        &fixture.comic_id,
        0,
        "ja",
        "zh-Hans",
    )
    .unwrap_err();

    assert!(error.to_string().contains("前往设置"));
    assert!(fixture
        .db
        .list_page_translations(&fixture.comic_id, 0)
        .unwrap()
        .is_empty());
}

#[test]
fn 未完成_ocr_时不请求远程服务() {
    let mut fixture = fixture_with_cached_ocr();
    let page_path = fixture.db.page_path(&fixture.comic_id, 0).unwrap();
    let hash = content_hash(&std::fs::read(page_path).unwrap());
    fixture.db.cache_set(&hash, "ocr", "not-json").unwrap();
    let transport = Arc::new(FakeTransport {
        calls: Mutex::new(vec![]),
    });
    let client = CompatibleApiClient::new(transport.clone());

    let error = translate_page(
        &mut fixture.db,
        &MemoryCredentials(Some("test-key".into())),
        &client,
        &fixture.comic_id,
        0,
        "ja",
        "zh-Hans",
    )
    .unwrap_err();

    assert!(error.to_string().contains("文字识别"));
    assert!(transport.calls.lock().unwrap().is_empty());
}

#[test]
fn 设置_dto_仅暴露_has_key_且空输入不覆盖已有凭据() {
    let fixture = fixture_with_cached_ocr();
    let credentials = UpdatingCredentials(Mutex::new(Some("saved-value".into())));
    let input = SaveTranslationSettingsInput {
        base_url: "https://api.example.test/v1".into(),
        model: "gpt-5".into(),
        protocol: ApiProtocol::Responses,
        auto_translate: false,
        api_key: Some(" ".into()),
        clear_api_key: false,
    };

    apply_translation_settings(&fixture.db, &credentials, input).unwrap();

    let dto = translation_settings_dto(&fixture.db, &credentials).unwrap();
    let serialized = serde_json::to_value(dto).unwrap();
    assert_eq!(
        serialized.get("hasKey").and_then(Value::as_bool),
        Some(true)
    );
    assert!(serialized.get("apiKey").is_none());
    assert_eq!(
        credentials.api_key().unwrap().as_deref(),
        Some("saved-value")
    );

    apply_translation_settings(
        &fixture.db,
        &credentials,
        SaveTranslationSettingsInput {
            base_url: "https://api.example.test/v1".into(),
            model: "gpt-5".into(),
            protocol: ApiProtocol::Responses,
            auto_translate: false,
            api_key: None,
            clear_api_key: true,
        },
    )
    .unwrap();
    assert_eq!(credentials.api_key().unwrap(), None);
}
