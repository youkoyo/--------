//! 任务调度器测试：优先级顺序、取消语义、缓存命中与失败不写缓存。

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use localmanga_reader_lib::engine::tasks::{AnalysisCache, AnalyzePage, Scheduler, TaskOutcome};
use localmanga_reader_lib::engine::{EngineError, OcrRequest, PageAnalysis};

struct CountingPipeline {
    calls: AtomicUsize,
    fail: bool,
}

impl AnalyzePage for CountingPipeline {
    fn analyze_page(&self, _request: &OcrRequest) -> Result<PageAnalysis, EngineError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.fail {
            return Err(EngineError::failed("模拟分析失败"));
        }
        Ok(PageAnalysis {
            width: 0,
            height: 0,
            boxes: vec![],
            reading_order: vec![],
            bubble_regions: vec![],
        })
    }
}

struct MemCache {
    map: Mutex<HashMap<String, PageAnalysis>>,
}

impl AnalysisCache for MemCache {
    fn get(&self, key: &str) -> Result<Option<PageAnalysis>, EngineError> {
        Ok(self.map.lock().unwrap().get(key).cloned())
    }
    fn put(&self, key: &str, analysis: &PageAnalysis) -> Result<(), EngineError> {
        self.map
            .lock()
            .unwrap()
            .insert(key.to_string(), analysis.clone());
        Ok(())
    }
}

fn req(id: &str) -> OcrRequest {
    OcrRequest {
        page_path: format!("D:/manga/{id}.png"),
        languages: vec!["ja".to_string()],
        request_id: id.to_string(),
    }
}

fn setup(fail: bool) -> (Scheduler, Arc<CountingPipeline>, Arc<MemCache>) {
    let pipeline = Arc::new(CountingPipeline {
        calls: AtomicUsize::new(0),
        fail,
    });
    let cache = Arc::new(MemCache {
        map: Mutex::new(HashMap::new()),
    });
    let scheduler = Scheduler::new(pipeline.clone(), cache.clone());
    (scheduler, pipeline, cache)
}

#[test]
fn 按优先级执行且同级先进先出() {
    let (scheduler, _, _) = setup(false);
    scheduler.submit(req("far"), "k-far".into(), 2);
    scheduler.submit(req("current"), "k-current".into(), 0);
    scheduler.submit(req("next1"), "k-next1".into(), 1);
    scheduler.submit(req("next2"), "k-next2".into(), 1);

    let order: Vec<String> = (0..4)
        .map(|_| scheduler.run_next().unwrap().request_id().to_string())
        .collect();
    assert_eq!(order, vec!["current", "next1", "next2", "far"]);
    assert!(scheduler.run_next().is_none(), "队列应为空");
}

#[test]
fn 取消的任务不执行分析也不写缓存() {
    let (scheduler, pipeline, cache) = setup(false);
    scheduler.submit(req("a"), "k-a".into(), 0);
    scheduler.submit(req("b"), "k-b".into(), 1);
    scheduler.cancel("a");
    assert_eq!(scheduler.pending_len(), 1);

    let outcome = scheduler.run_next().unwrap();
    assert!(matches!(outcome, TaskOutcome::Analyzed { .. }));
    assert_eq!(outcome.request_id(), "b");
    // a 被移除后队列已空，pipeline 只执行了 b 一次
    assert_eq!(pipeline.calls.load(Ordering::SeqCst), 1);
    assert!(cache.map.lock().unwrap().get("k-a").is_none());
}

#[test]
fn 成功分析写入缓存且重复提交命中缓存不再分析() {
    let (scheduler, pipeline, _) = setup(false);
    scheduler.submit(req("p"), "k-p".into(), 0);
    let outcome = scheduler.run_next().unwrap();
    assert!(matches!(outcome, TaskOutcome::Analyzed { .. }));
    assert_eq!(pipeline.calls.load(Ordering::SeqCst), 1);

    scheduler.submit(req("p2"), "k-p".into(), 0);
    let outcome = scheduler.run_next().unwrap();
    assert!(matches!(outcome, TaskOutcome::Cached { .. }));
    assert_eq!(
        pipeline.calls.load(Ordering::SeqCst),
        1,
        "缓存命中不应再分析"
    );
}

#[test]
fn 失败任务不写缓存() {
    let (scheduler, _, cache) = setup(true);
    scheduler.submit(req("bad"), "k-bad".into(), 0);
    let outcome = scheduler.run_next().unwrap();
    match outcome {
        TaskOutcome::Failed { error, .. } => {
            assert!(matches!(error, EngineError::Failed { .. }));
        }
        other => panic!("应为 Failed，实际 {}", std::any::type_name_of_val(&other)),
    }
    assert!(cache.map.lock().unwrap().get("k-bad").is_none());
}

#[test]
fn 相同缓存键重复提交只入队一次() {
    let (scheduler, pipeline, _) = setup(false);
    scheduler.submit(req("x"), "k-x".into(), 0);
    scheduler.submit(req("y"), "k-x".into(), 0);
    assert_eq!(scheduler.pending_len(), 1);
    let outcome = scheduler.run_next().unwrap();
    assert_eq!(outcome.request_id(), "x");
    assert_eq!(pipeline.calls.load(Ordering::SeqCst), 1);
}
