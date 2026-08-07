use std::path::Path;

use serde::Serialize;

use crate::database::Database;
use crate::engine::detect::RtDetrDetector;
use crate::engine::ocr::AdapterOcr;
use crate::engine::segment::HeuristicSegmenter;
use crate::engine::tasks::content_hash;
use crate::engine::{EngineError, OcrRequest, PageAnalysis, Pipeline};
use crate::import::AppError;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum PageAnalysisState {
    Idle,
    Ready { analysis: PageAnalysis },
    NeedsModel { model: String, message: String },
    Failed { message: String },
}

fn page_cache_key(
    db: &Database,
    comic_id: &str,
    page_index: usize,
) -> Result<(String, String), AppError> {
    let page_path = db.page_path(comic_id, page_index)?;
    let bytes =
        std::fs::read(&page_path).map_err(|err| AppError(format!("读取漫画页失败：{err}")))?;
    Ok((page_path, content_hash(&bytes)))
}

fn cached_analysis(
    db: &Database,
    comic_id: &str,
    page_index: usize,
) -> Result<Option<PageAnalysis>, AppError> {
    let (_, cache_key) = page_cache_key(db, comic_id, page_index)?;
    db.cache_get(&cache_key)?
        .map(|payload| {
            serde_json::from_str(&payload)
                .map_err(|err| AppError(format!("OCR 缓存解析失败：{err}")))
        })
        .transpose()
}

fn state_from_engine_error(error: EngineError) -> PageAnalysisState {
    match error {
        EngineError::NeedModel { model, message } => {
            PageAnalysisState::NeedsModel { model, message }
        }
        EngineError::Cancelled => PageAnalysisState::Failed {
            message: "识别任务已取消".into(),
        },
        EngineError::Failed { message } => PageAnalysisState::Failed { message },
    }
}

pub fn get_page_analysis(
    db: &Database,
    comic_id: &str,
    page_index: usize,
) -> Result<PageAnalysisState, AppError> {
    match cached_analysis(db, comic_id, page_index)? {
        Some(analysis) => Ok(PageAnalysisState::Ready { analysis }),
        None => Ok(PageAnalysisState::Idle),
    }
}

pub fn analyze_page(
    db: &Database,
    models_dir: &Path,
    comic_id: &str,
    page_index: usize,
    language: &str,
) -> Result<PageAnalysisState, AppError> {
    if let Some(analysis) = cached_analysis(db, comic_id, page_index)? {
        return Ok(PageAnalysisState::Ready { analysis });
    }

    let (page_path, cache_key) = page_cache_key(db, comic_id, page_index)?;
    let detector = match RtDetrDetector::load(&models_dir.join("detector.onnx")) {
        Ok(detector) => detector,
        Err(error) => return Ok(state_from_engine_error(error)),
    };
    let pipeline = Pipeline {
        detector,
        segmenter: HeuristicSegmenter,
        ocr: AdapterOcr::new(models_dir.to_path_buf()),
    };
    let request = OcrRequest {
        page_path,
        languages: vec![language.to_string()],
        request_id: format!("{comic_id}-{page_index}"),
    };

    match pipeline.analyze_page(&request) {
        Ok(analysis) => {
            let payload = serde_json::to_string(&analysis)
                .map_err(|err| AppError(format!("OCR 缓存序列化失败：{err}")))?;
            db.cache_set(&cache_key, "ocr", &payload)?;
            Ok(PageAnalysisState::Ready { analysis })
        }
        Err(error) => Ok(state_from_engine_error(error)),
    }
}
