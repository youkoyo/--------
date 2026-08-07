//! 后台模型下载队列。队列状态只存活于当前进程；文件完整性始终以磁盘校验结果为准。

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::engine::download::{CancelToken, DownloadManager, Fetcher};
use crate::engine::EngineError;
use crate::model_catalog::{model_packages, ModelPackageDefinition, PackageInstallState};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelTaskStatus {
    NotInstalled,
    Queued,
    Downloading,
    Failed,
    Installed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelPackageSnapshot {
    pub id: String,
    pub label: String,
    pub description: String,
    pub status: ModelTaskStatus,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_bytes_per_second: u64,
    pub current_file: Option<String>,
    pub error: Option<String>,
}

type SnapshotNotifier = Arc<dyn Fn(Vec<ModelPackageSnapshot>) + Send + Sync>;

struct TaskRecord {
    status: ModelTaskStatus,
    cancel: CancelToken,
    downloaded_bytes: u64,
    current_file: Option<String>,
    error: Option<String>,
    started_at: Option<Instant>,
}

#[derive(Default)]
struct DownloadState {
    tasks: HashMap<String, TaskRecord>,
    queue: VecDeque<String>,
    worker_running: bool,
}

pub struct ModelDownloadService {
    models_dir: PathBuf,
    fetcher: Arc<dyn Fetcher>,
    packages: Vec<ModelPackageDefinition>,
    state: Arc<Mutex<DownloadState>>,
    notify: SnapshotNotifier,
    progress_notify_interval: Duration,
}

impl ModelDownloadService {
    pub fn new(models_dir: PathBuf, fetcher: Arc<dyn Fetcher>, notify: SnapshotNotifier) -> Self {
        Self::with_packages(models_dir, fetcher, model_packages(), notify)
    }

    pub fn with_packages(
        models_dir: PathBuf,
        fetcher: Arc<dyn Fetcher>,
        packages: Vec<ModelPackageDefinition>,
        notify: SnapshotNotifier,
    ) -> Self {
        Self {
            models_dir,
            fetcher,
            packages,
            state: Arc::new(Mutex::new(DownloadState::default())),
            notify,
            progress_notify_interval: Duration::from_millis(250),
        }
    }

    /// 覆盖下载过程中进度推送的最小间隔；测试可设为 `Duration::ZERO` 以获得确定性行为。
    pub fn with_progress_notify_interval(mut self, interval: Duration) -> Self {
        self.progress_notify_interval = interval;
        self
    }

    pub fn snapshots(&self) -> Vec<ModelPackageSnapshot> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Self::build_snapshots(&self.packages, &self.models_dir, &state)
    }

    fn build_snapshots(
        packages: &[ModelPackageDefinition],
        models_dir: &Path,
        state: &DownloadState,
    ) -> Vec<ModelPackageSnapshot> {
        packages
            .iter()
            .map(|package| {
                let disk_status = match package.install_state(models_dir) {
                    PackageInstallState::Installed => ModelTaskStatus::Installed,
                    PackageInstallState::NotInstalled => ModelTaskStatus::NotInstalled,
                };
                let record = state.tasks.get(package.id);
                let status = record
                    .map(|task| task.status.clone())
                    .unwrap_or(disk_status);
                let speed = record
                    .and_then(|task| {
                        task.started_at.map(|started| {
                            let millis = started.elapsed().as_millis().max(1) as u64;
                            task.downloaded_bytes.saturating_mul(1000) / millis
                        })
                    })
                    .unwrap_or(0);
                ModelPackageSnapshot {
                    id: package.id.to_string(),
                    label: package.label.to_string(),
                    description: package.description.to_string(),
                    status,
                    downloaded_bytes: record.map(|task| task.downloaded_bytes).unwrap_or(0),
                    total_bytes: package.total_bytes(),
                    speed_bytes_per_second: speed,
                    current_file: record.and_then(|task| task.current_file.clone()),
                    error: record.and_then(|task| task.error.clone()),
                }
            })
            .collect()
    }

    pub fn queue(&self, package_id: &str) -> Result<(), String> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut visiting = HashSet::new();
        self.queue_with_dependencies(package_id, &mut state, &mut visiting)?;
        drop(state);
        self.emit();
        Ok(())
    }

    pub fn cancel(&self, package_id: &str) -> Result<(), String> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let task = state
            .tasks
            .get_mut(package_id)
            .ok_or_else(|| format!("下载任务不存在：{package_id}"))?;
        match task.status {
            ModelTaskStatus::Queued => {
                task.status = ModelTaskStatus::NotInstalled;
                task.current_file = None;
                state.queue.retain(|id| id != package_id);
            }
            ModelTaskStatus::Downloading => task.cancel.cancel(),
            _ => return Err(format!("当前任务无法取消：{package_id}")),
        }
        drop(state);
        self.emit();
        Ok(())
    }

    pub fn pending_ids(&self) -> Vec<String> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .queue
            .iter()
            .cloned()
            .collect()
    }

    pub fn run_until_idle(&self) {
        while self.run_next() {}
    }

    pub fn start_background(self: &Arc<Self>) {
        let should_start = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if state.worker_running || state.queue.is_empty() {
                false
            } else {
                state.worker_running = true;
                true
            }
        };
        if !should_start {
            return;
        }
        let service = Arc::clone(self);
        tauri::async_runtime::spawn_blocking(move || {
            service.run_until_idle();
            let mut state = service
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.worker_running = false;
            drop(state);
            service.emit();
        });
    }

    fn queue_with_dependencies(
        &self,
        package_id: &str,
        state: &mut DownloadState,
        visiting: &mut HashSet<String>,
    ) -> Result<(), String> {
        if !visiting.insert(package_id.to_string()) {
            return Err(format!("模型依赖存在循环：{package_id}"));
        }
        let package = self
            .package(package_id)
            .ok_or_else(|| format!("未知模型包：{package_id}"))?;
        for dependency in &package.dependencies {
            self.queue_with_dependencies(dependency, state, visiting)?;
        }
        visiting.remove(package_id);
        if package.install_state(&self.models_dir) == PackageInstallState::Installed {
            state.tasks.insert(
                package_id.to_string(),
                TaskRecord {
                    status: ModelTaskStatus::Installed,
                    cancel: CancelToken::new(),
                    downloaded_bytes: package.total_bytes(),
                    current_file: None,
                    error: None,
                    started_at: None,
                },
            );
            return Ok(());
        }
        if let Some(existing) = state.tasks.get(package_id) {
            if matches!(
                existing.status,
                ModelTaskStatus::Queued | ModelTaskStatus::Downloading
            ) {
                return Ok(());
            }
        }
        state.tasks.insert(
            package_id.to_string(),
            TaskRecord {
                status: ModelTaskStatus::Queued,
                cancel: CancelToken::new(),
                downloaded_bytes: 0,
                current_file: None,
                error: None,
                started_at: None,
            },
        );
        state.queue.push_back(package_id.to_string());
        Ok(())
    }

    fn run_next(&self) -> bool {
        let Some((package, cancel)) = self.take_next() else {
            return false;
        };
        self.emit();
        let total = package.total_bytes();
        let result = self.download_package(&package, &cancel);
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let task = state
            .tasks
            .get_mut(package.id)
            .expect("active task must exist");
        match result {
            Ok(()) => {
                task.status = ModelTaskStatus::Installed;
                task.downloaded_bytes = total;
                task.current_file = None;
                task.error = None;
            }
            Err(EngineError::Cancelled) => {
                task.status = ModelTaskStatus::NotInstalled;
                task.current_file = None;
                task.error = None;
            }
            Err(error) => {
                task.status = ModelTaskStatus::Failed;
                task.current_file = None;
                task.error = Some(error.to_string());
            }
        }
        drop(state);
        self.emit();
        true
    }

    fn take_next(&self) -> Option<(ModelPackageDefinition, CancelToken)> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let package_id = state.queue.pop_front()?;
        let task = state.tasks.get_mut(&package_id)?;
        task.status = ModelTaskStatus::Downloading;
        task.started_at = Some(Instant::now());
        let cancel = task.cancel.clone();
        let package = self.package(&package_id)?;
        Some((package, cancel))
    }

    fn download_package(
        &self,
        package: &ModelPackageDefinition,
        cancel: &CancelToken,
    ) -> Result<(), EngineError> {
        let mut completed: u64 = 0;
        let last_progress_emit = Arc::new(Mutex::new(None::<Instant>));
        for file in &package.files {
            let state = Arc::clone(&self.state);
            let notify = Arc::clone(&self.notify);
            let packages = self.packages.clone();
            let models_dir = self.models_dir.clone();
            let last_emit = Arc::clone(&last_progress_emit);
            let interval = self.progress_notify_interval;
            let package_id = package.id.to_string();
            let name = file.name.clone();
            let base = completed;
            let manager = DownloadManager::new(
                Arc::clone(&self.fetcher),
                self.models_dir.clone(),
                Box::new(move |_file_name, downloaded, _file_total| {
                    let mut pending_emit = None;
                    {
                        let mut state = state
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        if let Some(task) = state.tasks.get_mut(&package_id) {
                            task.downloaded_bytes = base.saturating_add(downloaded);
                            task.current_file = Some(name.clone());
                        }
                        let mut last = last_emit
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        if last.map_or(true, |since| since.elapsed() >= interval) {
                            *last = Some(Instant::now());
                            pending_emit =
                                Some(Self::build_snapshots(&packages, &models_dir, &state));
                        }
                    }
                    // 在锁外推送，避免 notify 回调反向进入服务时死锁。
                    if let Some(snapshots) = pending_emit {
                        notify(snapshots);
                    }
                }),
            );
            manager.ensure_files(std::slice::from_ref(file), cancel)?;
            completed = completed.saturating_add(file.size);
        }
        Ok(())
    }

    fn package(&self, id: &str) -> Option<ModelPackageDefinition> {
        self.packages
            .iter()
            .find(|package| package.id == id)
            .cloned()
    }

    fn emit(&self) {
        (self.notify)(self.snapshots());
    }
}
