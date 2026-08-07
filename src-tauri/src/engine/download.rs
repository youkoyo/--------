//! 模型下载管理器：断点续传、`.part` 保留、镜像回退、SHA-256 校验与取消。

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use reqwest::header::RANGE;
use reqwest::StatusCode;
use sha2::{Digest, Sha256};

use super::EngineError;

/// 单个待下载文件。`name` 必须是目标模型目录下的相对路径。
#[derive(Debug, Clone)]
pub struct ModelFile {
    pub name: String,
    pub mirrors: Vec<String>,
    pub size: u64,
    /// 小写或大写的 SHA-256 十六进制；空字符串仅用于旧的通用下载测试。
    pub sha256: String,
}

/// Fetcher 在写入前报告服务器是否愿意处理 Range；避免完整响应被误追加到已有 `.part`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchOutcome {
    Written,
    RangeNotHonored,
}

/// 网络层抽象：测试用内存实现，生产用 `ReqwestFetcher`。
pub trait Fetcher: Send + Sync {
    fn fetch(
        &self,
        url: &str,
        range_from: Option<u64>,
        writer: &mut dyn Write,
        cancel: &CancelToken,
    ) -> Result<FetchOutcome, EngineError>;
}

impl<T: Fetcher + ?Sized> Fetcher for Arc<T> {
    fn fetch(
        &self,
        url: &str,
        range_from: Option<u64>,
        writer: &mut dyn Write,
        cancel: &CancelToken,
    ) -> Result<FetchOutcome, EngineError> {
        (**self).fetch(url, range_from, writer, cancel)
    }
}

/// 进度回调：相对文件名、已下载字节、目标字节。
pub type ProgressFn = Box<dyn Fn(&str, u64, u64) + Send + Sync>;

/// 可跨线程共享的取消标记。取消不会删除任何已落盘分块。
#[derive(Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// 生产 HTTP Fetcher。Range 未获 `206 Partial Content` 确认时不写入响应体。
pub struct ReqwestFetcher {
    client: reqwest::blocking::Client,
}

impl Default for ReqwestFetcher {
    fn default() -> Self {
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(20))
            .timeout(std::time::Duration::from_secs(90))
            .build()
            .expect("构建 HTTP 客户端失败");
        Self { client }
    }
}

impl Fetcher for ReqwestFetcher {
    fn fetch(
        &self,
        url: &str,
        range_from: Option<u64>,
        writer: &mut dyn Write,
        cancel: &CancelToken,
    ) -> Result<FetchOutcome, EngineError> {
        if cancel.is_cancelled() {
            return Err(EngineError::Cancelled);
        }
        let mut request = self.client.get(url);
        if let Some(offset) = range_from {
            request = request.header(RANGE, format!("bytes={offset}-"));
        }
        let mut response = request
            .send()
            .map_err(|err| EngineError::failed(format!("网络请求失败：{err}")))?;
        if range_from.is_some() && response.status() != StatusCode::PARTIAL_CONTENT {
            return Ok(FetchOutcome::RangeNotHonored);
        }
        response = response
            .error_for_status()
            .map_err(|err| EngineError::failed(format!("下载响应失败：{err}")))?;

        let mut buffer = [0_u8; 64 * 1024];
        loop {
            if cancel.is_cancelled() {
                return Err(EngineError::Cancelled);
            }
            let read = response
                .read(&mut buffer)
                .map_err(|err| EngineError::failed(format!("读取下载响应失败：{err}")))?;
            if read == 0 {
                break;
            }
            writer
                .write_all(&buffer[..read])
                .map_err(|err| EngineError::failed(format!("写入下载分块失败：{err}")))?;
        }
        Ok(FetchOutcome::Written)
    }
}

pub struct DownloadManager<F: Fetcher> {
    fetcher: F,
    dest_dir: PathBuf,
    on_progress: ProgressFn,
}

impl<F: Fetcher> DownloadManager<F> {
    pub fn new(fetcher: F, dest_dir: PathBuf, on_progress: ProgressFn) -> Self {
        Self {
            fetcher,
            dest_dir,
            on_progress,
        }
    }

    pub fn ensure_files(
        &self,
        files: &[ModelFile],
        cancel: &CancelToken,
    ) -> Result<(), EngineError> {
        for file in files {
            self.ensure_file(file, cancel)?;
        }
        Ok(())
    }

    fn ensure_file(&self, file: &ModelFile, cancel: &CancelToken) -> Result<(), EngineError> {
        if cancel.is_cancelled() {
            return Err(EngineError::Cancelled);
        }
        let dest = self.dest_dir.join(&file.name);
        if is_verified_file(&dest, file) {
            return Ok(());
        }

        let part = self.dest_dir.join(format!("{}.part", file.name));
        let mut downloaded = file_size(&part);
        if file.size > 0 && downloaded > file.size {
            std::fs::remove_file(&part)
                .map_err(|err| EngineError::failed(format!("重置异常分块失败：{err}")))?;
            downloaded = 0;
        }

        let mut last_error = String::new();
        for url in &file.mirrors {
            if cancel.is_cancelled() {
                return Err(EngineError::Cancelled);
            }
            match self.download_from(url, &part, downloaded, file, cancel) {
                Ok(DownloadAttempt::Written) => {
                    verify_part(&part, file)?;
                    std::fs::rename(&part, &dest).map_err(|err| {
                        EngineError::failed(format!("落盘 {} 失败：{err}", dest.display()))
                    })?;
                    return Ok(());
                }
                Ok(DownloadAttempt::RestartFromZero) => {
                    std::fs::remove_file(&part).map_err(|err| {
                        EngineError::failed(format!("重置不支持 Range 的分块失败：{err}"))
                    })?;
                    match self.download_from(url, &part, 0, file, cancel)? {
                        DownloadAttempt::Written => {
                            verify_part(&part, file)?;
                            std::fs::rename(&part, &dest).map_err(|err| {
                                EngineError::failed(format!("落盘 {} 失败：{err}", dest.display()))
                            })?;
                            return Ok(());
                        }
                        DownloadAttempt::RestartFromZero => {
                            last_error = "服务器未提供可下载的完整响应".to_string();
                        }
                    }
                }
                Err(EngineError::Cancelled) => return Err(EngineError::Cancelled),
                Err(error) => {
                    last_error = error.to_string();
                    downloaded = file_size(&part);
                }
            }
        }
        Err(EngineError::failed(format!(
            "下载 {} 失败（已保留分块可续传）：{}",
            file.name, last_error
        )))
    }

    fn download_from(
        &self,
        url: &str,
        part: &Path,
        range_from: u64,
        file: &ModelFile,
        cancel: &CancelToken,
    ) -> Result<DownloadAttempt, EngineError> {
        if let Some(parent) = part.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| EngineError::failed(format!("创建下载目录失败：{err}")))?;
        }
        let mut output = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(part)
            .map_err(|err| {
                EngineError::failed(format!("打开分块 {} 失败：{err}", part.display()))
            })?;
        let total = file.size.max(range_from);
        let mut written = range_from;
        (self.on_progress)(&file.name, written, total);
        let mut sink = ProgressWriter {
            inner: &mut output,
            written: &mut written,
            total,
            name: &file.name,
            callback: &self.on_progress,
        };
        match self.fetcher.fetch(
            url,
            (range_from > 0).then_some(range_from),
            &mut sink,
            cancel,
        )? {
            FetchOutcome::Written => {
                sink.flush()
                    .map_err(|err| EngineError::failed(format!("刷新分块失败：{err}")))?;
                if cancel.is_cancelled() {
                    return Err(EngineError::Cancelled);
                }
                Ok(DownloadAttempt::Written)
            }
            FetchOutcome::RangeNotHonored => Ok(DownloadAttempt::RestartFromZero),
        }
    }
}

enum DownloadAttempt {
    Written,
    RestartFromZero,
}

struct ProgressWriter<'a> {
    inner: &'a mut File,
    written: &'a mut u64,
    total: u64,
    name: &'a str,
    callback: &'a ProgressFn,
}

impl Write for ProgressWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let written = self.inner.write(bytes)?;
        *self.written += written as u64;
        (self.callback)(self.name, *self.written, self.total);
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

pub fn is_verified_file(path: &Path, file: &ModelFile) -> bool {
    if !path.is_file() || (file.size > 0 && file_size(path) != file.size) {
        return false;
    }
    file.sha256.is_empty()
        || sha256_file(path)
            .map(|actual| actual.eq_ignore_ascii_case(&file.sha256))
            .unwrap_or(false)
}

fn verify_part(path: &Path, file: &ModelFile) -> Result<(), EngineError> {
    if file.size > 0 && file_size(path) != file.size {
        return Err(EngineError::failed(format!(
            "下载文件大小不匹配：期望 {} 字节，实际 {} 字节",
            file.size,
            file_size(path)
        )));
    }
    if !file.sha256.is_empty() {
        let actual = sha256_file(path)?;
        if !actual.eq_ignore_ascii_case(&file.sha256) {
            return Err(EngineError::failed("SHA-256 校验失败，未安装模型文件"));
        }
    }
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String, EngineError> {
    let mut input = File::open(path).map_err(|err| {
        EngineError::failed(format!("读取校验文件 {} 失败：{err}", path.display()))
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = input
            .read(&mut buffer)
            .map_err(|err| EngineError::failed(format!("读取校验文件失败：{err}")))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path)
        .map(|metadata| metadata.len())
        .unwrap_or(0)
}
