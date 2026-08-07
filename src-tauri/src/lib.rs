pub mod compatible_api;
pub mod credentials;
pub mod database;
pub mod engine;
pub mod import;
pub mod importers;
pub mod model_catalog;
pub mod model_downloads;
pub mod online_translation;
pub mod translation;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use compatible_api::{validate_base_url, CompatibleApiClient, ReqwestTransport};
use credentials::{
    CredentialStore, DpapiFileCredentialStore, ResilientCredentialStore, WindowsCredentialStore,
};
use database::{
    ApiProtocol, Comic, Database, GlossaryEntry, NewComic, PageCorrection, PageTranslation,
    Progress, TranslationSettings,
};
use import::AppError;
use importers::ImportedComic;
use model_downloads::{ModelDownloadService, ModelPackageSnapshot};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};

struct AppState {
    db: Arc<Mutex<Database>>,
    cache_dir: PathBuf,
    models_dir: PathBuf,
    model_downloads: Arc<ModelDownloadService>,
    credentials: Arc<dyn CredentialStore>,
    api_client: Arc<CompatibleApiClient>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveTranslationSettingsInput {
    pub base_url: String,
    pub model: String,
    pub protocol: ApiProtocol,
    pub auto_translate: bool,
    pub api_key: Option<String>,
    pub clear_api_key: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationSettingsDto {
    pub base_url: String,
    pub model: String,
    pub protocol: ApiProtocol,
    pub auto_translate: bool,
    pub has_key: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TranslationConnectionResult {
    model: String,
    protocol: ApiProtocol,
}

fn default_translation_settings() -> TranslationSettings {
    TranslationSettings {
        base_url: "https://api.openai.com/v1".into(),
        model: "gpt-5".into(),
        protocol: ApiProtocol::ChatCompletions,
        auto_translate: false,
    }
}

pub fn translation_settings_dto(
    db: &Database,
    credentials: &dyn CredentialStore,
) -> Result<TranslationSettingsDto, AppError> {
    let settings = db
        .get_translation_settings()?
        .unwrap_or_else(default_translation_settings);
    Ok(TranslationSettingsDto {
        base_url: settings.base_url,
        model: settings.model,
        protocol: settings.protocol,
        auto_translate: settings.auto_translate,
        has_key: credentials
            .api_key()?
            .is_some_and(|value| !value.trim().is_empty()),
    })
}

pub fn apply_translation_settings(
    db: &Database,
    credentials: &dyn CredentialStore,
    input: SaveTranslationSettingsInput,
) -> Result<(), AppError> {
    let base_url = validate_base_url(&input.base_url)?;
    let model = input.model.trim();
    if model.is_empty() {
        return Err(AppError("请填写翻译模型名称".into()));
    }
    if input.clear_api_key {
        credentials.clear_api_key()?;
    } else if let Some(api_key) = input.api_key.filter(|value| !value.trim().is_empty()) {
        credentials.save_api_key(api_key.trim())?;
    }
    db.save_translation_settings(&TranslationSettings {
        base_url,
        model: model.into(),
        protocol: input.protocol,
        auto_translate: input.auto_translate,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportResultDto {
    comic: Comic,
    pages: Vec<String>,
}

/// 统一导入入口：图片文件夹 / CBZ/ZIP / PDF。
/// 原子写入 SQLite（失败不留半条记录），返回作品与页列表。
#[tauri::command]
fn import_source(state: tauri::State<AppState>, path: String) -> Result<ImportResultDto, AppError> {
    let imported: ImportedComic =
        importers::import_source(&PathBuf::from(&path), &state.cache_dir)?;
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError("数据库忙，请重试".into()))?;
    let comic = db.import_comic(
        &NewComic {
            title: imported.comic.title,
            source_path: imported.comic.source_path,
            source_kind: imported.comic.source_kind,
            page_count: imported.comic.page_count,
            cover_path: imported.comic.cover_path,
        },
        &imported.pages,
    )?;
    Ok(ImportResultDto {
        comic,
        pages: imported.pages,
    })
}

#[tauri::command]
fn list_comics(state: tauri::State<AppState>) -> Result<Vec<Comic>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError("数据库忙，请重试".into()))?;
    db.list_comics()
}

#[tauri::command]
fn list_pages(state: tauri::State<AppState>, comic_id: String) -> Result<Vec<String>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError("数据库忙，请重试".into()))?;
    db.list_pages(&comic_id)
}

#[tauri::command]
fn save_progress(
    state: tauri::State<AppState>,
    comic_id: String,
    page_index: usize,
    scroll_ratio: f64,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError("数据库忙，请重试".into()))?;
    db.save_progress(&comic_id, page_index, scroll_ratio)
}

#[tauri::command]
fn get_progress(
    state: tauri::State<AppState>,
    comic_id: String,
) -> Result<Option<Progress>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError("数据库忙，请重试".into()))?;
    db.get_progress(&comic_id)
}

#[tauri::command]
fn upsert_glossary(
    state: tauri::State<AppState>,
    comic_id: String,
    source: String,
    target: String,
) -> Result<(), AppError> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError("数据库忙，请重试".into()))?;
    db.upsert_glossary(&comic_id, &source, &target)
}

#[tauri::command]
fn list_glossary(
    state: tauri::State<AppState>,
    comic_id: String,
) -> Result<Vec<GlossaryEntry>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError("数据库忙，请重试".into()))?;
    db.list_glossary(&comic_id)
}

#[tauri::command]
fn get_page_analysis(
    state: tauri::State<AppState>,
    comic_id: String,
    page_index: usize,
) -> Result<translation::PageAnalysisState, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError("数据库忙，请重试".into()))?;
    translation::get_page_analysis(&db, &comic_id, page_index)
}

#[tauri::command]
async fn analyze_page(
    state: tauri::State<'_, AppState>,
    comic_id: String,
    page_index: usize,
    language: String,
) -> Result<translation::PageAnalysisState, AppError> {
    let db = state.db.clone();
    let models_dir = state.models_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = db.lock().map_err(|_| AppError("数据库忙，请重试".into()))?;
        translation::analyze_page(&db, &models_dir, &comic_id, page_index, &language)
    })
    .await
    .map_err(|err| AppError(format!("识别任务异常：{err}")))?
}

#[tauri::command]
fn list_page_corrections(
    state: tauri::State<AppState>,
    comic_id: String,
    page_index: usize,
) -> Result<Vec<PageCorrection>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError("数据库忙，请重试".into()))?;
    db.list_page_corrections(&comic_id, page_index)
}

#[tauri::command]
fn upsert_page_correction(
    state: tauri::State<AppState>,
    comic_id: String,
    page_index: usize,
    box_id: String,
    source: String,
    target: String,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError("数据库忙，请重试".into()))?;
    db.upsert_page_correction(&comic_id, page_index, &box_id, &source, &target)
}

#[tauri::command]
fn list_model_packages(state: tauri::State<AppState>) -> Vec<ModelPackageSnapshot> {
    state.model_downloads.snapshots()
}

#[tauri::command]
fn queue_model_package(state: tauri::State<AppState>, package_id: String) -> Result<(), AppError> {
    state.model_downloads.queue(&package_id).map_err(AppError)?;
    state.model_downloads.start_background();
    Ok(())
}

#[tauri::command]
fn cancel_model_package(state: tauri::State<AppState>, package_id: String) -> Result<(), AppError> {
    state.model_downloads.cancel(&package_id).map_err(AppError)
}

#[tauri::command]
fn get_translation_settings(
    state: tauri::State<AppState>,
) -> Result<TranslationSettingsDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError("数据库忙，请重试".into()))?;
    translation_settings_dto(&db, state.credentials.as_ref())
}

#[tauri::command]
fn save_translation_settings(
    state: tauri::State<AppState>,
    input: SaveTranslationSettingsInput,
) -> Result<TranslationSettingsDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError("数据库忙，请重试".into()))?;
    apply_translation_settings(&db, state.credentials.as_ref(), input)?;
    translation_settings_dto(&db, state.credentials.as_ref())
}

#[tauri::command]
async fn test_translation_connection(
    state: tauri::State<'_, AppState>,
) -> Result<TranslationConnectionResult, AppError> {
    let (settings, api_key) = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError("数据库忙，请重试".into()))?;
        let settings = db
            .get_translation_settings()?
            .ok_or_else(|| AppError("请前往设置配置翻译服务".into()))?;
        let api_key = state
            .credentials
            .api_key()?
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| AppError("请前往设置配置翻译服务".into()))?;
        (settings, api_key)
    };
    let client = state.api_client.clone();
    let settings_for_request = settings.clone();
    tauri::async_runtime::spawn_blocking(move || {
        client.test_connection(&settings_for_request, &api_key)
    })
    .await
    .map_err(|error| AppError(format!("测试翻译服务异常：{error}")))??;
    Ok(TranslationConnectionResult {
        model: settings.model,
        protocol: settings.protocol,
    })
}

#[tauri::command]
fn list_page_translations(
    state: tauri::State<AppState>,
    comic_id: String,
    page_index: usize,
) -> Result<Vec<PageTranslation>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError("数据库忙，请重试".into()))?;
    db.list_page_translations(&comic_id, page_index)
}

#[tauri::command]
async fn translate_page(
    state: tauri::State<'_, AppState>,
    comic_id: String,
    page_index: usize,
    source_language: String,
    target_language: String,
) -> Result<online_translation::PageTranslationResult, AppError> {
    let prepared = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError("数据库忙，请重试".into()))?;
        online_translation::prepare_translation(
            &db,
            state.credentials.as_ref(),
            &comic_id,
            page_index,
            &source_language,
            &target_language,
        )?
    };
    let client = state.api_client.clone();
    let (prepared, (response, latency_ms)) = tauri::async_runtime::spawn_blocking(move || {
        online_translation::send_translation(&client, &prepared).map(|result| (prepared, result))
    })
    .await
    .map_err(|error| AppError(format!("翻译任务异常：{error}")))??;
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError("数据库忙，请重试".into()))?;
    online_translation::persist_translation(&mut db, prepared, response, latency_ms)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let cache_dir = app.path().app_cache_dir()?.join("pages");
            let models_dir = data_dir.join("models");
            let db = Arc::new(Mutex::new(Database::open(&data_dir.join("library.db"))?));
            let app_handle = app.handle().clone();
            let model_downloads = Arc::new(ModelDownloadService::new(
                models_dir.clone(),
                Arc::new(engine::download::ReqwestFetcher::default()),
                Arc::new(move |snapshots| {
                    let _ = app_handle.emit("model-download-progress", snapshots);
                }),
            ));
            let credentials: Arc<dyn CredentialStore> = Arc::new(ResilientCredentialStore::new(
                Box::new(WindowsCredentialStore),
                Box::new(DpapiFileCredentialStore::new(
                    data_dir
                        .join("credentials")
                        .join("translation-api-key.dpapi"),
                )),
            ));
            let api_client = Arc::new(CompatibleApiClient::new(Arc::new(
                ReqwestTransport::default(),
            )));
            app.manage(AppState {
                db,
                cache_dir,
                models_dir,
                model_downloads,
                credentials,
                api_client,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            import_source,
            list_comics,
            list_pages,
            save_progress,
            get_progress,
            upsert_glossary,
            list_glossary,
            get_page_analysis,
            analyze_page,
            list_page_corrections,
            upsert_page_correction,
            list_model_packages,
            queue_model_package,
            cancel_model_package,
            get_translation_settings,
            save_translation_settings,
            test_translation_connection,
            list_page_translations,
            translate_page,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
