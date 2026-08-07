use std::io::Write;
use std::sync::Arc;

use sha2::{Digest, Sha256};

use localmanga_reader_lib::engine::download::{CancelToken, FetchOutcome, Fetcher, ModelFile};
use localmanga_reader_lib::engine::EngineError;
use localmanga_reader_lib::model_catalog::ModelPackageDefinition;
use localmanga_reader_lib::model_downloads::{ModelDownloadService, ModelTaskStatus};

struct FailingFetcher;

impl Fetcher for FailingFetcher {
    fn fetch(
        &self,
        _url: &str,
        _range_from: Option<u64>,
        _writer: &mut dyn Write,
        _cancel: &CancelToken,
    ) -> Result<FetchOutcome, EngineError> {
        Err(EngineError::failed("simulated network failure"))
    }
}

fn file(name: &str, content: &[u8]) -> ModelFile {
    ModelFile {
        name: name.to_string(),
        mirrors: vec![format!("https://example.invalid/{name}")],
        size: content.len() as u64,
        sha256: format!("{:x}", Sha256::digest(content)),
    }
}

fn package(
    id: &'static str,
    dependencies: Vec<&'static str>,
    file_name: &str,
) -> ModelPackageDefinition {
    ModelPackageDefinition {
        id,
        label: id,
        description: id,
        dependencies,
        files: vec![file(file_name, b"verified-model")],
    }
}

fn service(dir: &std::path::Path) -> ModelDownloadService {
    ModelDownloadService::with_packages(
        dir.to_path_buf(),
        Arc::new(FailingFetcher),
        vec![
            package("comic-detector", vec![], "detector.onnx"),
            package("japanese-ocr", vec!["comic-detector"], "manga/model.onnx"),
            package("english-ocr", vec!["comic-detector"], "english/model.onnx"),
        ],
        Arc::new(|_| {}),
    )
}

fn status(service: &ModelDownloadService, id: &str) -> ModelTaskStatus {
    service
        .snapshots()
        .into_iter()
        .find(|snapshot| snapshot.id == id)
        .unwrap()
        .status
}

#[test]
fn dependencies_are_queued_first_and_duplicate_queue_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let service = service(dir.path());

    service.queue("japanese-ocr").unwrap();
    service.queue("japanese-ocr").unwrap();

    assert_eq!(
        service.pending_ids(),
        vec!["comic-detector", "japanese-ocr"]
    );
    assert_eq!(status(&service, "comic-detector"), ModelTaskStatus::Queued);
    assert_eq!(status(&service, "japanese-ocr"), ModelTaskStatus::Queued);
}

#[test]
fn failed_download_is_retryable_and_keeps_the_part_file() {
    let dir = tempfile::tempdir().unwrap();
    let service = service(dir.path());

    service.queue("english-ocr").unwrap();
    service.run_until_idle();

    let snapshot = service
        .snapshots()
        .into_iter()
        .find(|snapshot| snapshot.id == "english-ocr")
        .unwrap();
    assert_eq!(snapshot.status, ModelTaskStatus::Failed);
    assert!(snapshot.error.unwrap().contains("下载"));
    assert!(dir.path().join("english/model.onnx.part").exists());
}

struct ChunkedFetcher;

impl Fetcher for ChunkedFetcher {
    fn fetch(
        &self,
        _url: &str,
        _range_from: Option<u64>,
        writer: &mut dyn Write,
        _cancel: &CancelToken,
    ) -> Result<FetchOutcome, EngineError> {
        writer
            .write_all(b"verified-")
            .map_err(|err| EngineError::failed(format!("模拟写入失败：{err}")))?;
        writer
            .write_all(b"model")
            .map_err(|err| EngineError::failed(format!("模拟写入失败：{err}")))?;
        Ok(FetchOutcome::Written)
    }
}

#[test]
fn progress_is_emitted_during_download_not_only_at_boundaries() {
    let dir = tempfile::tempdir().unwrap();
    let emissions = Arc::new(std::sync::Mutex::new(Vec::new()));
    let recorder = Arc::clone(&emissions);
    let service = ModelDownloadService::with_packages(
        dir.path().to_path_buf(),
        Arc::new(ChunkedFetcher),
        vec![package("comic-detector", vec![], "detector.onnx")],
        Arc::new(move |snapshots| recorder.lock().unwrap().push(snapshots)),
    )
    .with_progress_notify_interval(std::time::Duration::ZERO);

    service.queue("comic-detector").unwrap();
    service.run_until_idle();

    let emissions = emissions.lock().unwrap();
    let has_intermediate_progress = emissions.iter().any(|batch| {
        batch.iter().any(|snapshot| {
            snapshot.id == "comic-detector"
                && snapshot.status == ModelTaskStatus::Downloading
                && snapshot.downloaded_bytes > 0
                && snapshot.downloaded_bytes < snapshot.total_bytes
        })
    });
    assert!(
        has_intermediate_progress,
        "下载过程中应推送中间进度快照，实际只有：{emissions:?}"
    );
}

#[test]
fn cancelling_a_queued_package_removes_it_without_deleting_other_tasks() {
    let dir = tempfile::tempdir().unwrap();
    let service = service(dir.path());

    service.queue("english-ocr").unwrap();
    service.cancel("english-ocr").unwrap();

    assert_eq!(service.pending_ids(), vec!["comic-detector"]);
    assert_eq!(
        status(&service, "english-ocr"),
        ModelTaskStatus::NotInstalled
    );
}
