use std::collections::HashMap;
use std::time::Instant;

use serde::Serialize;

use crate::compatible_api::{
    CompatibleApiClient, TranslationBox, TranslationRequest, TranslationResponse,
};
use crate::credentials::CredentialStore;
use crate::database::{Database, NewPageTranslation, TranslationSettings};
use crate::import::AppError;
use crate::translation::{get_page_analysis, PageAnalysisState};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageTranslationResult {
    pub model: String,
    pub latency_ms: u64,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
}

/// 已从本地数据库取出的翻译工作。网络请求不需要持有 SQLite 锁。
pub struct PreparedPageTranslation {
    settings: TranslationSettings,
    api_key: String,
    request: TranslationRequest,
    comic_id: String,
    page_index: usize,
    source_language: String,
    target_language: String,
    source_by_id: HashMap<String, String>,
}

pub fn prepare_translation(
    db: &Database,
    credentials: &dyn CredentialStore,
    comic_id: &str,
    page_index: usize,
    source_language: &str,
    target_language: &str,
) -> Result<PreparedPageTranslation, AppError> {
    let settings = db
        .get_translation_settings()?
        .ok_or_else(|| AppError("请前往设置配置翻译服务".into()))?;
    let api_key = credentials
        .api_key()?
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| AppError("请前往设置配置翻译服务".into()))?;
    let analysis = match get_page_analysis(db, comic_id, page_index)
        .map_err(|_| AppError("请先完成当前页文字识别".into()))?
    {
        PageAnalysisState::Ready { analysis } if !analysis.boxes.is_empty() => analysis,
        _ => return Err(AppError("请先完成当前页文字识别".into())),
    };
    let source_by_id = analysis
        .boxes
        .iter()
        .map(|box_| (box_.id.clone(), box_.text.clone()))
        .collect();
    Ok(PreparedPageTranslation {
        settings,
        api_key,
        request: TranslationRequest {
            source_language: source_language.into(),
            target_language: target_language.into(),
            boxes: analysis
                .boxes
                .iter()
                .map(|box_| TranslationBox {
                    id: box_.id.clone(),
                    source: box_.text.clone(),
                })
                .collect(),
            glossary: db.list_glossary(comic_id)?,
        },
        comic_id: comic_id.into(),
        page_index,
        source_language: source_language.into(),
        target_language: target_language.into(),
        source_by_id,
    })
}

pub fn send_translation(
    client: &CompatibleApiClient,
    prepared: &PreparedPageTranslation,
) -> Result<(TranslationResponse, u64), AppError> {
    let started = Instant::now();
    let response = client.translate(
        &prepared.settings,
        &prepared.api_key,
        prepared.request.clone(),
    )?;
    Ok((response, started.elapsed().as_millis() as u64))
}

pub fn persist_translation(
    db: &mut Database,
    prepared: PreparedPageTranslation,
    response: TranslationResponse,
    latency_ms: u64,
) -> Result<PageTranslationResult, AppError> {
    let entries: Vec<NewPageTranslation> = response
        .translations
        .iter()
        .map(|translation| NewPageTranslation {
            comic_id: prepared.comic_id.clone(),
            page_index: prepared.page_index,
            box_id: translation.id.clone(),
            ocr_source: prepared.source_by_id[&translation.id].clone(),
            target: translation.target.clone(),
            source_language: prepared.source_language.clone(),
            target_language: prepared.target_language.clone(),
            provider_model: response.model.clone(),
            latency_ms,
            input_tokens: response.input_tokens,
            output_tokens: response.output_tokens,
        })
        .collect();
    db.upsert_page_translations(&entries)?;
    Ok(PageTranslationResult {
        model: response.model,
        latency_ms,
        input_tokens: response.input_tokens,
        output_tokens: response.output_tokens,
    })
}

pub fn translate_page(
    db: &mut Database,
    credentials: &dyn CredentialStore,
    client: &CompatibleApiClient,
    comic_id: &str,
    page_index: usize,
    source_language: &str,
    target_language: &str,
) -> Result<PageTranslationResult, AppError> {
    let prepared = prepare_translation(
        db,
        credentials,
        comic_id,
        page_index,
        source_language,
        target_language,
    )?;
    let (response, latency_ms) = send_translation(client, &prepared)?;
    persist_translation(db, prepared, response, latency_ms)
}
