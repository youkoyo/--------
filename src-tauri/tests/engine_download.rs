//! 下载管理器测试：完整下载、断点续传、镜像切换、失败保留分块。

use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};

use localmanga_reader_lib::engine::download::{
    CancelToken, DownloadManager, FetchOutcome, Fetcher, ModelFile,
};
use localmanga_reader_lib::engine::EngineError;

/// 内存 Fetcher：URL → 数据；可配置失败 URL；记录请求（含 Range）。
struct FakeFetcher {
    data: HashMap<String, Vec<u8>>,
    fail_urls: Vec<String>,
    requests: Arc<Mutex<Vec<(String, Option<u64>)>>>,
}

impl Fetcher for FakeFetcher {
    fn fetch(
        &self,
        url: &str,
        range_from: Option<u64>,
        writer: &mut dyn Write,
        _cancel: &CancelToken,
    ) -> Result<FetchOutcome, EngineError> {
        self.requests
            .lock()
            .unwrap()
            .push((url.to_string(), range_from));
        if self.fail_urls.iter().any(|u| u == url) {
            return Err(EngineError::failed("模拟网络失败"));
        }
        let data = self
            .data
            .get(url)
            .ok_or_else(|| EngineError::failed("404"))?;
        let start = range_from.unwrap_or(0) as usize;
        if start > data.len() {
            return Err(EngineError::failed("Range 越界"));
        }
        writer
            .write_all(&data[start..])
            .map_err(|e| EngineError::failed(format!("写入：{e}")))?;
        Ok(FetchOutcome::Written)
    }
}

fn file(name: &str, mirrors: &[&str], size: u64) -> ModelFile {
    ModelFile {
        name: name.to_string(),
        mirrors: mirrors.iter().map(|s| s.to_string()).collect(),
        size,
        sha256: String::new(),
    }
}

fn verified_file(name: &str, mirrors: &[&str], content: &[u8]) -> ModelFile {
    use sha2::{Digest, Sha256};

    ModelFile {
        name: name.to_string(),
        mirrors: mirrors.iter().map(|s| s.to_string()).collect(),
        size: content.len() as u64,
        sha256: format!("{:x}", Sha256::digest(content)),
    }
}

#[test]
fn 完整下载写入目标文件并跳过已存在文件() {
    let dir = tempfile::tempdir().unwrap();
    let content = b"model-bytes".to_vec();
    let requests = Arc::new(Mutex::new(vec![]));
    let fetcher = FakeFetcher {
        data: HashMap::from([("https://m1/a.onnx".to_string(), content.clone())]),
        fail_urls: vec![],
        requests: requests.clone(),
    };
    let dm = DownloadManager::new(fetcher, dir.path().to_path_buf(), Box::new(|_, _, _| {}));
    let f = file("a.onnx", &["https://m1/a.onnx"], content.len() as u64);

    dm.ensure_files(&[f.clone()], &CancelToken::new()).unwrap();
    assert_eq!(std::fs::read(dir.path().join("a.onnx")).unwrap(), content);
    assert!(
        !dir.path().join("a.onnx.part").exists(),
        "完成后分块应被清理"
    );

    // 再次 ensure：大小匹配直接跳过，不发请求
    dm.ensure_files(&[f], &CancelToken::new()).unwrap();
    assert_eq!(requests.lock().unwrap().len(), 1, "已完成文件不应重复下载");
}

#[test]
fn 分块存在时按range续传并拼接() {
    let dir = tempfile::tempdir().unwrap();
    let full = b"0123456789".to_vec();
    // 预置 4 字节分块
    std::fs::write(dir.path().join("m.onnx.part"), &full[..4]).unwrap();
    let requests = Arc::new(Mutex::new(vec![]));
    let fetcher = FakeFetcher {
        data: HashMap::from([("https://m1/m.onnx".to_string(), full.clone())]),
        fail_urls: vec![],
        requests: requests.clone(),
    };
    let dm = DownloadManager::new(fetcher, dir.path().to_path_buf(), Box::new(|_, _, _| {}));

    dm.ensure_files(
        &[file("m.onnx", &["https://m1/m.onnx"], full.len() as u64)],
        &CancelToken::new(),
    )
    .unwrap();

    assert_eq!(std::fs::read(dir.path().join("m.onnx")).unwrap(), full);
    let reqs = requests.lock().unwrap();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].1, Some(4), "应从第 4 字节续传");
}

#[test]
fn 首镜像失败自动切换下一镜像() {
    let dir = tempfile::tempdir().unwrap();
    let content = b"via-mirror-2".to_vec();
    let fetcher = FakeFetcher {
        data: HashMap::from([("https://m2/b.onnx".to_string(), content.clone())]),
        fail_urls: vec!["https://m1/b.onnx".to_string()],
        requests: Arc::new(Mutex::new(vec![])),
    };
    let dm = DownloadManager::new(fetcher, dir.path().to_path_buf(), Box::new(|_, _, _| {}));

    dm.ensure_files(
        &[file(
            "b.onnx",
            &["https://m1/b.onnx", "https://m2/b.onnx"],
            content.len() as u64,
        )],
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(std::fs::read(dir.path().join("b.onnx")).unwrap(), content);
}

#[test]
fn 全部镜像失败保留分块且报错() {
    let dir = tempfile::tempdir().unwrap();
    let fetcher = FakeFetcher {
        data: HashMap::from([("https://m1/c.onnx".to_string(), b"partial-data".to_vec())]),
        fail_urls: vec!["https://m1/c.onnx".to_string()],
        requests: Arc::new(Mutex::new(vec![])),
    };
    // 预置半截分块
    std::fs::write(dir.path().join("c.onnx.part"), b"partial-").unwrap();
    let dm = DownloadManager::new(fetcher, dir.path().to_path_buf(), Box::new(|_, _, _| {}));

    let err = dm
        .ensure_files(
            &[file("c.onnx", &["https://m1/c.onnx"], 12)],
            &CancelToken::new(),
        )
        .unwrap_err();
    assert!(err.to_string().contains("已保留分块"));
    assert_eq!(
        std::fs::read(dir.path().join("c.onnx.part")).unwrap(),
        b"partial-",
        "失败不应破坏已有分块"
    );
    assert!(!dir.path().join("c.onnx").exists());
}

#[test]
fn hash_mismatch_keeps_part_and_never_installs_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let expected_content = b"expected-model";
    let fetcher = FakeFetcher {
        data: HashMap::from([(
            "https://m1/bad.onnx".to_string(),
            vec![b'x'; expected_content.len()],
        )]),
        fail_urls: vec![],
        requests: Arc::new(Mutex::new(vec![])),
    };
    let manager = DownloadManager::new(fetcher, dir.path().to_path_buf(), Box::new(|_, _, _| {}));
    let expected = verified_file("bad.onnx", &["https://m1/bad.onnx"], expected_content);

    let err = manager
        .ensure_files(&[expected], &CancelToken::new())
        .unwrap_err();

    assert!(err.to_string().contains("SHA-256"));
    assert!(!dir.path().join("bad.onnx").exists());
    assert!(dir.path().join("bad.onnx.part").exists());
}

struct NoRangeFetcher {
    content: Vec<u8>,
    calls: Arc<Mutex<Vec<Option<u64>>>>,
}

impl Fetcher for NoRangeFetcher {
    fn fetch(
        &self,
        _url: &str,
        range_from: Option<u64>,
        writer: &mut dyn Write,
        _cancel: &CancelToken,
    ) -> Result<FetchOutcome, EngineError> {
        self.calls.lock().unwrap().push(range_from);
        if range_from.is_some() {
            return Ok(FetchOutcome::RangeNotHonored);
        }
        writer
            .write_all(&self.content)
            .map_err(|err| EngineError::failed(err.to_string()))?;
        Ok(FetchOutcome::Written)
    }
}

#[test]
fn range_not_honored_restarts_from_zero_without_appending() {
    let dir = tempfile::tempdir().unwrap();
    let content = b"model-from-zero".to_vec();
    std::fs::write(dir.path().join("m.onnx.part"), b"old-part").unwrap();
    let calls = Arc::new(Mutex::new(vec![]));
    let manager = DownloadManager::new(
        NoRangeFetcher {
            content: content.clone(),
            calls: calls.clone(),
        },
        dir.path().to_path_buf(),
        Box::new(|_, _, _| {}),
    );

    manager
        .ensure_files(
            &[verified_file("m.onnx", &["https://m1/m.onnx"], &content)],
            &CancelToken::new(),
        )
        .unwrap();

    assert_eq!(std::fs::read(dir.path().join("m.onnx")).unwrap(), content);
    assert_eq!(*calls.lock().unwrap(), vec![Some(8), None]);
    assert!(!dir.path().join("m.onnx.part").exists());
}

#[test]
fn cancellation_never_installs_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let content = b"model".to_vec();
    let fetcher = FakeFetcher {
        data: HashMap::from([("https://m1/cancel.onnx".to_string(), content.clone())]),
        fail_urls: vec![],
        requests: Arc::new(Mutex::new(vec![])),
    };
    let cancel = CancelToken::new();
    cancel.cancel();
    let manager = DownloadManager::new(fetcher, dir.path().to_path_buf(), Box::new(|_, _, _| {}));

    let err = manager
        .ensure_files(
            &[verified_file(
                "cancel.onnx",
                &["https://m1/cancel.onnx"],
                &content,
            )],
            &cancel,
        )
        .unwrap_err();

    assert!(matches!(err, EngineError::Cancelled));
    assert!(!dir.path().join("cancel.onnx").exists());
}
