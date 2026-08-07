//! OCR 任务调度：优先级队列（当前页 0 / 相邻页 1 / 其余 2，同级 FIFO）、
//! 取消语义（取消的任务不执行、不写缓存）、SQLite 内容缓存。
//!
//! 核心为同步可测结构；tokio 工作线程与 Tauri 事件在 lib.rs 包装层接入。

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use super::{Detector, EngineError, OcrEngine, OcrRequest, PageAnalysis, Pipeline, Segmenter};

/// 分析能力抽象（生产为 Pipeline，测试为伪实现）。
pub trait AnalyzePage: Send + Sync {
    fn analyze_page(&self, request: &OcrRequest) -> Result<PageAnalysis, EngineError>;
}

impl<D: Detector, S: Segmenter, O: OcrEngine> AnalyzePage for Pipeline<D, S, O> {
    fn analyze_page(&self, request: &OcrRequest) -> Result<PageAnalysis, EngineError> {
        Pipeline::analyze_page(self, request)
    }
}

/// 分析结果缓存（生产为 SQLite task_cache 表，测试为内存）。
pub trait AnalysisCache: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<PageAnalysis>, EngineError>;
    fn put(&self, key: &str, analysis: &PageAnalysis) -> Result<(), EngineError>;
}

#[derive(Debug, Clone)]
pub struct QueuedTask {
    pub request: OcrRequest,
    pub cache_key: String,
    pub priority: u8,
    seq: u64,
}

#[derive(Debug)]
pub enum TaskOutcome {
    /// 命中缓存（未触发分析）
    Cached {
        request_id: String,
        analysis: PageAnalysis,
    },
    /// 完成分析并写入缓存
    Analyzed {
        request_id: String,
        analysis: PageAnalysis,
    },
    /// 分析失败（不写缓存）
    Failed {
        request_id: String,
        error: EngineError,
    },
    /// 已取消（不分析、不写缓存）
    Cancelled { request_id: String },
}

impl TaskOutcome {
    pub fn request_id(&self) -> &str {
        match self {
            Self::Cached { request_id, .. }
            | Self::Analyzed { request_id, .. }
            | Self::Failed { request_id, .. }
            | Self::Cancelled { request_id } => request_id,
        }
    }
}

/// 页面内容哈希（FNV-1a 64）：作为 task_cache 的键。
pub fn content_hash(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// SQLite 缓存适配：PageAnalysis 序列化为 JSON 存 task_cache（kind=ocr）。
/// rusqlite Connection 非 Sync，经 Mutex 共享（与 AppState 同一把锁）。
pub struct SqliteCache(pub Arc<Mutex<crate::database::Database>>);

impl AnalysisCache for SqliteCache {
    fn get(&self, key: &str) -> Result<Option<PageAnalysis>, EngineError> {
        let db = self
            .0
            .lock()
            .map_err(|_| EngineError::failed("数据库忙，请重试"))?;
        match db.cache_get(key) {
            Ok(Some(payload)) => serde_json::from_str(&payload)
                .map(Some)
                .map_err(|e| EngineError::failed(format!("缓存解析失败：{e}"))),
            Ok(None) => Ok(None),
            Err(e) => Err(EngineError::failed(e.to_string())),
        }
    }

    fn put(&self, key: &str, analysis: &PageAnalysis) -> Result<(), EngineError> {
        let payload = serde_json::to_string(analysis)
            .map_err(|e| EngineError::failed(format!("缓存序列化失败：{e}")))?;
        let db = self
            .0
            .lock()
            .map_err(|_| EngineError::failed("数据库忙，请重试"))?;
        db.cache_set(key, "ocr", &payload)
            .map_err(|e| EngineError::failed(e.to_string()))
    }
}

/// 优先级队列调度器。线程安全；run_next 由工作线程循环驱动。
pub struct Scheduler {
    pipeline: Arc<dyn AnalyzePage>,
    cache: Arc<dyn AnalysisCache>,
    queue: Mutex<Vec<QueuedTask>>,
    cancelled: Mutex<HashSet<String>>,
    next_seq: Mutex<u64>,
}

impl Scheduler {
    pub fn new(pipeline: Arc<dyn AnalyzePage>, cache: Arc<dyn AnalysisCache>) -> Self {
        Self {
            pipeline,
            cache,
            queue: Mutex::new(Vec::new()),
            cancelled: Mutex::new(HashSet::new()),
            next_seq: Mutex::new(0),
        }
    }

    /// 提交任务。同 cache_key 重复提交会去重（队列中已存在则跳过）。
    pub fn submit(&self, request: OcrRequest, cache_key: String, priority: u8) {
        let mut queue = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        if queue.iter().any(|t| t.cache_key == cache_key) {
            return;
        }
        let mut seq = self.next_seq.lock().unwrap_or_else(|e| e.into_inner());
        queue.push(QueuedTask {
            request,
            cache_key,
            priority,
            seq: *seq,
        });
        *seq += 1;
    }

    /// 取消任务：从队列移除并标记，保证已开始执行的任务也不会写缓存。
    pub fn cancel(&self, request_id: &str) {
        let mut queue = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        queue.retain(|t| t.request.request_id != request_id);
        let mut cancelled = self.cancelled.lock().unwrap_or_else(|e| e.into_inner());
        cancelled.insert(request_id.to_string());
    }

    pub fn pending_len(&self) -> usize {
        self.queue.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    fn is_cancelled(&self, request_id: &str) -> bool {
        self.cancelled
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(request_id)
    }

    /// 取最高优先级任务执行一次；队列为空返回 None。
    /// 契约：一次任务只产生一个结果；取消的任务不执行分析、不写缓存；
    /// 失败任务不写缓存。
    pub fn run_next(&self) -> Option<TaskOutcome> {
        let task = {
            let mut queue = self.queue.lock().unwrap_or_else(|e| e.into_inner());
            let best = queue
                .iter()
                .enumerate()
                .min_by_key(|(_, t)| (t.priority, t.seq))
                .map(|(i, _)| i)?;
            queue.remove(best)
        };
        let request_id = task.request.request_id.clone();

        if self.is_cancelled(&request_id) {
            return Some(TaskOutcome::Cancelled { request_id });
        }
        if let Ok(Some(analysis)) = self.cache.get(&task.cache_key) {
            return Some(TaskOutcome::Cached {
                request_id,
                analysis,
            });
        }
        match self.pipeline.analyze_page(&task.request) {
            Ok(analysis) => {
                // 分析期间被取消：丢弃结果，不写缓存
                if self.is_cancelled(&request_id) {
                    return Some(TaskOutcome::Cancelled { request_id });
                }
                if self.cache.put(&task.cache_key, &analysis).is_err() {
                    // 缓存写入失败不视为任务失败：结果仍可回传
                    return Some(TaskOutcome::Analyzed {
                        request_id,
                        analysis,
                    });
                }
                Some(TaskOutcome::Analyzed {
                    request_id,
                    analysis,
                })
            }
            Err(error) => Some(TaskOutcome::Failed { request_id, error }),
        }
    }
}
