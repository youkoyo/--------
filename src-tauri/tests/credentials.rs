use std::sync::Mutex;

use localmanga_reader_lib::credentials::{
    CredentialStore, DpapiFileCredentialStore, ResilientCredentialStore, WindowsCredentialStore,
};
use localmanga_reader_lib::import::AppError;

struct MemoryCredentialStore(Mutex<Option<String>>);

impl CredentialStore for MemoryCredentialStore {
    fn api_key(&self) -> Result<Option<String>, AppError> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn save_api_key(&self, value: &str) -> Result<(), AppError> {
        *self.0.lock().unwrap() = Some(value.to_string());
        Ok(())
    }

    fn clear_api_key(&self) -> Result<(), AppError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

/// 模拟"写入报告成功但读不回"的系统凭据库——本机 Windows 凭据管理器的真实故障模式。
struct WriteOnlyStore;

impl CredentialStore for WriteOnlyStore {
    fn api_key(&self) -> Result<Option<String>, AppError> {
        Ok(None)
    }

    fn save_api_key(&self, _value: &str) -> Result<(), AppError> {
        Ok(())
    }

    fn clear_api_key(&self) -> Result<(), AppError> {
        Ok(())
    }
}

/// 模拟彻底不可用的系统凭据库（读写都报错）。
struct BrokenStore;

impl CredentialStore for BrokenStore {
    fn api_key(&self) -> Result<Option<String>, AppError> {
        Err(AppError("凭据库不可用".into()))
    }

    fn save_api_key(&self, _value: &str) -> Result<(), AppError> {
        Err(AppError("凭据库不可用".into()))
    }

    fn clear_api_key(&self) -> Result<(), AppError> {
        Ok(())
    }
}

#[test]
fn 凭据仓储可保存读取和清除密钥() {
    let store = MemoryCredentialStore(Mutex::new(None));
    assert_eq!(store.api_key().unwrap(), None);

    store.save_api_key("test-key").unwrap();
    assert_eq!(store.api_key().unwrap().as_deref(), Some("test-key"));

    store.clear_api_key().unwrap();
    assert_eq!(store.api_key().unwrap(), None);
}

#[test]
fn dpapi文件存储真实回环且不落明文() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("translation-api-key.dpapi");
    let store = DpapiFileCredentialStore::new(path.clone());
    assert_eq!(store.api_key().unwrap(), None);

    store.save_api_key("sk-含中文密钥").unwrap();
    // 换实例读取，模拟跨进程
    let another = DpapiFileCredentialStore::new(path.clone());
    assert_eq!(another.api_key().unwrap().as_deref(), Some("sk-含中文密钥"));

    let raw = std::fs::read_to_string(&path).unwrap();
    assert!(!raw.contains("sk-含中文密钥"), "凭据文件不应包含明文");

    another.clear_api_key().unwrap();
    assert_eq!(another.api_key().unwrap(), None);
    assert!(!path.exists());
}

#[test]
fn 主存储健康时直接使用主存储并清空备用() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("key.dpapi");
    let fallback = DpapiFileCredentialStore::new(path.clone());
    fallback.save_api_key("stale-fallback-key").unwrap();

    let store = ResilientCredentialStore::new(
        Box::new(MemoryCredentialStore(Mutex::new(None))),
        Box::new(DpapiFileCredentialStore::new(path.clone())),
    );
    store.save_api_key("primary-key").unwrap();
    assert_eq!(store.api_key().unwrap().as_deref(), Some("primary-key"));
    assert!(!path.exists(), "主存储健康时应清掉备用存储的旧值");
}

#[test]
fn 主存储假写时回退到备用存储() {
    let dir = tempfile::tempdir().unwrap();
    let store = ResilientCredentialStore::new(
        Box::new(WriteOnlyStore),
        Box::new(DpapiFileCredentialStore::new(dir.path().join("key.dpapi"))),
    );

    store.save_api_key("fallback-key").unwrap();
    assert_eq!(store.api_key().unwrap().as_deref(), Some("fallback-key"));

    store.clear_api_key().unwrap();
    assert_eq!(store.api_key().unwrap(), None);
}

#[test]
fn 主存储报错时回退到备用存储() {
    let dir = tempfile::tempdir().unwrap();
    let store = ResilientCredentialStore::new(
        Box::new(BrokenStore),
        Box::new(DpapiFileCredentialStore::new(dir.path().join("key.dpapi"))),
    );

    store.save_api_key("fallback-key").unwrap();
    assert_eq!(store.api_key().unwrap().as_deref(), Some("fallback-key"));
}

#[test]
#[ignore = "直连真实 Windows 凭据管理器，仅手动运行：cargo test --test credentials -- --ignored --nocapture"]
fn windows凭据库真实读写回环() {
    let store = WindowsCredentialStore;
    store.clear_api_key().unwrap();
    assert_eq!(store.api_key().unwrap(), None, "起始应为空");

    store.save_api_key("manual-roundtrip-key").unwrap();
    let read_back = store.api_key().unwrap();
    assert_eq!(
        read_back.as_deref(),
        Some("manual-roundtrip-key"),
        "set_password 返回成功但读不回，说明系统凭据库写入未持久化"
    );

    store.clear_api_key().unwrap();
    assert_eq!(store.api_key().unwrap(), None, "清理后应为空");
}
