# 本地 OCR 模型下载与任务中心 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 让用户在应用内按阅读语言下载、恢复、取消和重试本地 OCR 模型，并从阅读器缺模型状态进入任务中心。

**Architecture:** Rust 的固定模型目录是唯一可信下载清单；可取消的后台下载服务在应用数据目录写入并推送任务快照。React 的 `model-store` 负责 Tauri 命令和事件，任务页面显示快照，阅读器仅在后端真实返回 `needsModel` 时提供下载入口。

**Tech Stack:** Tauri 2、Rust、reqwest blocking + rustls、sha2、React 19、TypeScript、Vitest、Testing Library。

## Global Constraints

- 只下载当前 OCR 管线实际使用的检测、日文、韩文、英文模型；不加入 LaMa、在线 API、Token、消字或嵌字。
- 模型 URL、目标相对路径、固定修订、文件大小和 SHA-256 必须只在 Rust 目录中定义；前端只能提交已知 package ID。
- 模型位于应用数据目录的 `models/`，并与 `RtDetrDetector`、`AdapterOcr` 当前路径兼容。
- 下载默认不自动发起；依赖由用户点击包时加入队列；同一包只能有一个活跃任务。
- 校验失败的文件绝不能成为 `installed`；取消与失败必须保留 `.part`，用于后续续传。
- 用户明确要求：不创建分支、不暂存、不提交 Git。所有任务完成后保持工作区修改未提交。
- 测试不得请求真实网络；使用内存 Fetcher 和 Tauri API mock。

---

## 文件结构

| 文件 | 责任 |
| --- | --- |
| `src-tauri/src/engine/download.rs` | Range 下载、镜像回退、SHA-256 校验、取消与安全续传。 |
| `src-tauri/src/model_catalog.rs` | 固定包、依赖、不可变 URL 和文件校验清单。 |
| `src-tauri/src/model_downloads.rs` | 后台串行任务队列、快照、取消和事件回调。 |
| `src-tauri/src/lib.rs` | 服务初始化及 Tauri 下载命令。 |
| `src-tauri/tests/engine_download.rs` | 下载器的断点、镜像、重启、取消、哈希回归。 |
| `src-tauri/tests/model_downloads.rs` | 包依赖、状态扫描、去重与失败任务回归。 |
| `src/lib/domain.ts` | 前端模型包与任务状态 DTO。 |
| `src/lib/model-store.ts` | 命令和 `model-download-progress` 事件适配。 |
| `src/lib/model-store.test.ts` | 命令参数与事件订阅回归。 |
| `src/features/tasks/TaskCenterPage.tsx` | 下载与任务主页面及状态装载。 |
| `src/features/tasks/ModelPackageCard.tsx` | 单个模型包的状态、进度和操作。 |
| `src/features/tasks/TaskCenterPage.test.tsx` | 页面状态、下载、重试、取消回归。 |
| `src/features/translation/TranslationHud.tsx` | 缺模型时的安全下载入口。 |
| `src/features/reader/ReaderPage.tsx` | 将 OCR 要求映射为包 ID，并把导航请求上交。 |
| `src/App.tsx`、`src/app/AppShell.tsx` | `library/tasks/reader` 视图导航。 |
| `src/App.test.tsx`、`src/features/reader/ReaderPage.test.tsx` | 路由和阅读器深链回归。 |
| `src/app/theme.css` | 任务中心、模型卡和移动端样式。 |
| `README.md` | 已实现的本地模型下载行为、来源、许可和未实现范围。 |

### Task 1: 可验证、可恢复的底层模型下载器

**Files:**
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/engine/download.rs`
- Modify: `src-tauri/tests/engine_download.rs`

**Interfaces:**
- Produces `ModelFile { name, mirrors, size, sha256 }`、`FetchOutcome`、`CancelToken`、`ReqwestFetcher` 和 `DownloadManager::ensure_files(&[ModelFile], &CancelToken)`。
- Consumed by Task 2 的模型目录与 Task 3 的后台服务。

- [ ] **Step 1: 写出会失败的下载器测试**

在现有 `FakeFetcher` 中记录 `range_from`，并加入 `range_supported: bool` 与 `cancel_after_write: Option<Arc<AtomicBool>>`。让它按以下契约返回：

```rust
fn fetch(&self, _url: &str, range_from: Option<u64>, writer: &mut dyn Write)
    -> Result<FetchOutcome, EngineError> {
    if range_from.is_some() && !self.range_supported {
        return Ok(FetchOutcome::RangeNotHonored);
    }
    writer.write_all(&data[range_from.unwrap_or(0) as usize..])?;
    Ok(FetchOutcome::Written)
}

#[test]
fn 服务端不支持_range_时安全地从零重启() {
    std::fs::write(dir.path().join("m.onnx.part"), b"old-").unwrap();
    let manager = DownloadManager::new(fake_without_range, dir.path().into());
    manager.ensure_files(&[file_with_sha("m.onnx", b"model")], &CancelToken::new()).unwrap();
    assert_eq!(std::fs::read(dir.path().join("m.onnx")).unwrap(), b"model");
    assert!(!dir.path().join("m.onnx.part").exists());
}

#[test]
fn 哈希不匹配时不安装最终文件且保留分块() {
    let err = manager.ensure_files(&[file_with_sha("bad.onnx", b"expected")], &CancelToken::new()).unwrap_err();
    assert!(err.to_string().contains("SHA-256"));
    assert!(!dir.path().join("bad.onnx").exists());
    assert!(dir.path().join("bad.onnx.part").exists());
}

#[test]
fn 取消后保留分块并报告已取消() {
    let cancel = CancelToken::new();
    cancel.cancel();
    assert!(matches!(manager.ensure_files(&[file_with_sha("x.onnx", b"x")], &cancel), Err(EngineError::Cancelled)));
    assert!(!dir.path().join("x.onnx").exists());
}
```

- [ ] **Step 2: 运行测试，确认缺少接口而失败**

Run: `cargo test --manifest-path src-tauri\Cargo.toml --test engine_download`

Expected: 编译失败，指出 `FetchOutcome`、`CancelToken`、`sha256` 字段或新的 `ensure_files` 参数尚不存在。

- [ ] **Step 3: 实现最小安全下载契约**

在 `Cargo.toml` 的 `[dependencies]` 增加：

```toml
reqwest = { version = "0.12", default-features = false, features = ["blocking", "rustls-tls"] }
sha2 = "0.10"
```

将 `download.rs` 的公开结构替换为以下核心接口，并让原有完整下载、镜像回退和 `.part` 测试迁移到新参数：

```rust
#[derive(Debug, Clone)]
pub struct ModelFile {
    pub name: String,
    pub mirrors: Vec<String>,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchOutcome { Written, RangeNotHonored }

pub trait Fetcher: Send + Sync {
    fn fetch(&self, url: &str, range_from: Option<u64>, writer: &mut dyn Write)
        -> Result<FetchOutcome, EngineError>;
}

#[derive(Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);
impl CancelToken {
    pub fn new() -> Self { Self::default() }
    pub fn cancel(&self) { self.0.store(true, Ordering::Release); }
    pub fn is_cancelled(&self) -> bool { self.0.load(Ordering::Acquire) }
}
```

`ReqwestFetcher` 使用 `reqwest::blocking::Client`，带 `Range: bytes={offset}-` 请求头。若 `range_from` 存在且 HTTP 状态不是 `206 Partial Content`，在写入任何字节前返回 `FetchOutcome::RangeNotHonored`；任何 4xx/5xx 经 `error_for_status` 转成 `EngineError::failed`。读响应时以 64 KiB 缓冲分段写入，并在每次写前后检查 `CancelToken`。

`DownloadManager` 的构造函数接收 `Arc<dyn Fetcher>` 与进度闭包；`ensure_files` 接收 token。遇到 `RangeNotHonored` 时删除当前 `.part`，以同一镜像和 `None` offset 重试一次；任何完成候选都先检查长度、再流式 SHA-256 校验、最后 `rename`。失败、校验失败和取消不执行 rename；只在成功后删除 `.part`。提供供目录扫描复用的函数：

```rust
pub fn is_verified_file(path: &Path, file: &ModelFile) -> bool {
    path.is_file() && file_size(path) == file.size && sha256_file(path).is_ok_and(|sum| sum.eq_ignore_ascii_case(&file.sha256))
}
```

- [ ] **Step 4: 运行下载器测试，确认通过**

Run: `cargo test --manifest-path src-tauri\Cargo.toml --test engine_download`

Expected: 完整下载、已有文件跳过、Range 续传、无 Range 安全重启、镜像回退、校验失败、取消保留 `.part` 全部 PASS。

- [ ] **Step 5: 保持未提交状态**

不要执行 `git add` 或 `git commit`。用户明确要求本轮不产生 Git 写入。

### Task 2: 固定模型目录与已安装状态扫描

**Files:**
- Create: `src-tauri/src/model_catalog.rs`
- Modify: `src-tauri/src/lib.rs`
- Create: `src-tauri/tests/model_catalog.rs`

**Interfaces:**
- Consumes Task 1 的 `download::ModelFile` 与 `is_verified_file`。
- Produces `ModelPackageDefinition`、`model_packages()`、`package_for_requirement()`、`PackageInstallState`，供 Task 3 服务和 Task 5 阅读器映射使用。

- [ ] **Step 1: 写出会失败的模型目录测试**

新建 `model_catalog.rs` 测试，验证目录不会接受陌生 URL，且必须要求全部文件真实通过 SHA-256：

```rust
#[test]
fn 日文包依赖检测模型且模型名可反查包_id() {
    let jp = package("japanese-ocr").unwrap();
    assert_eq!(jp.dependencies, vec!["comic-detector"]);
    assert_eq!(package_for_requirement("manga-ocr"), Some("japanese-ocr"));
    assert_eq!(package_for_requirement("untrusted.onnx"), None);
}

#[test]
fn 只有全部文件校验成功才是已安装() {
    let dir = tempfile::tempdir().unwrap();
    let package = synthetic_package("sample", vec![synthetic_file("model.onnx", b"good")]);
    std::fs::write(dir.path().join("model.onnx"), b"bad").unwrap();
    assert_eq!(package.install_state(dir.path()), PackageInstallState::NotInstalled);
    std::fs::write(dir.path().join("model.onnx"), b"good").unwrap();
    assert_eq!(package.install_state(dir.path()), PackageInstallState::Installed);
}
```

- [ ] **Step 2: 运行测试，确认目录尚不存在**

Run: `cargo test --manifest-path src-tauri\Cargo.toml --test model_catalog`

Expected: 编译失败，指出 `model_catalog` module、`package_for_requirement` 或 `PackageInstallState` 未定义。

- [ ] **Step 3: 实现不可变包清单**

创建 `model_catalog.rs`。所有 `ModelFile.name` 使用相对于 `models_dir` 的固定正斜杠路径；Windows 上通过 `models_dir.join(&file.name)` 使用。定义：

```rust
pub struct ModelPackageDefinition {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub dependencies: Vec<&'static str>,
    pub files: Vec<ModelFile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageInstallState { Installed, NotInstalled }

pub fn package_for_requirement(model: &str) -> Option<&'static str> {
    match model {
        "detector.onnx" => Some("comic-detector"),
        "manga-ocr" => Some("japanese-ocr"),
        "korean-rec" => Some("korean-ocr"),
        "english-rec" => Some("english-ocr"),
        _ => None,
    }
}
```

写入下面的精确文件数据（每个 URL 的第二项只是同一修订的镜像；所有字节与 SHA-256 来自 `spikes/models/` 已验证产物）：

```text
comic-detector / detector.onnx / 168481531 / 065744E91C0594AD8663AA8B870CE3FB27222942EDED5A3CC388CE23421BD195
  https://huggingface.co/ogkalu/comic-text-and-bubble-detector/resolve/16e8a62/detector.onnx
  https://hf-mirror.com/ogkalu/comic-text-and-bubble-detector/resolve/16e8a62/detector.onnx
japanese-ocr / manga-ocr/encoder_model.onnx / 343454249 / 15FA8155FE9BC1A7D25D9BB353DEBAA4DEF033D0174E907DBD2DD6D995DEF85F
japanese-ocr / manga-ocr/decoder_model.onnx / 117480262 / EF7765261E9D1CDC34D89356986C2BBC2A082897F753A89605AE80FDFA61F5E8
japanese-ocr / manga-ocr/vocab.txt / 30216 / 5CB5C5586D98A2F331D9F8828E4586479B0611BFBA5D8C3B6DADFFC84D6A36A3
  https://huggingface.co/mayocream/manga-ocr-onnx/resolve/24b1277/{filename}
  https://hf-mirror.com/mayocream/manga-ocr-onnx/resolve/24b1277/{filename}
korean-ocr / korean-rec/rec.onnx / 13401252 / 322F140154C820FCB83C3D24CFE42C9EC70DD1A1834163306A7338136E4F1EAA
korean-ocr / korean-rec/dict.txt / 47451 / A88071C68C01707489BAA79EBE0405B7BEB5CCA229F4FC94CC3EF992328802D7
  https://huggingface.co/monkt/paddleocr-onnx/resolve/7b02d0a/languages/korean/{filename}
  https://hf-mirror.com/monkt/paddleocr-onnx/resolve/7b02d0a/languages/korean/{filename}
english-ocr / english-rec/rec.onnx / 7830888 / 4E16DEB22C4DA6468BDCA539B2CD3C8687825538B67109177C47D359AB994CD7
english-ocr / english-rec/dict.txt / 1416 / E025A66D31F327BA0C232E03F407AE8D105E1E709E7CCB3F408AA778C24E70D6
  https://huggingface.co/monkt/paddleocr-onnx/resolve/7b02d0a/languages/english/{filename}
  https://hf-mirror.com/monkt/paddleocr-onnx/resolve/7b02d0a/languages/english/{filename}
```

对每个包实现 `total_bytes()`、`install_state(&Path)`；只有 `is_verified_file` 对所有文件为 true 时返回 `Installed`。在 `lib.rs` 添加 `pub mod model_catalog;`，不改现有 OCR 调用路径。

- [ ] **Step 4: 运行目录测试，确认通过**

Run: `cargo test --manifest-path src-tauri\Cargo.toml --test model_catalog`

Expected: 包依赖、需求映射与哈希安装扫描全部 PASS。

- [ ] **Step 5: 保持未提交状态**

不要执行 `git add` 或 `git commit`。

### Task 3: 后台下载服务、快照与 Tauri 命令

**Files:**
- Create: `src-tauri/src/model_downloads.rs`
- Modify: `src-tauri/src/lib.rs`
- Create: `src-tauri/tests/model_downloads.rs`

**Interfaces:**
- Consumes Task 1 `DownloadManager`/`CancelToken` 与 Task 2 `ModelPackageDefinition`。
- Produces serializable `ModelPackageSnapshot { id, label, description, status, downloaded_bytes, total_bytes, speed_bytes_per_second, current_file, error }` 和 `ModelDownloadService`。
- Exposes Tauri commands `list_model_packages`、`queue_model_package`、`cancel_model_package` 以及事件 `model-download-progress`。

- [ ] **Step 1: 写出会失败的服务测试**

使用 Task 1 的内存 Fetcher 和合成包目录，测试队列、不重复、依赖和取消：

```rust
#[test]
fn 排队日文包先排检测模型且不重复排队() {
    service.queue("japanese-ocr").unwrap();
    service.queue("japanese-ocr").unwrap();
    let snapshots = service.snapshots();
    assert_eq!(snapshot(&snapshots, "comic-detector").status, ModelTaskStatus::Queued);
    assert_eq!(snapshot(&snapshots, "japanese-ocr").status, ModelTaskStatus::Queued);
    assert_eq!(service.pending_ids(), vec!["comic-detector", "japanese-ocr"]);
}

#[test]
fn 失败任务显示可重试且_part_仍存在() {
    service.queue("english-ocr").unwrap();
    service.run_until_idle();
    let task = snapshot(&service.snapshots(), "english-ocr");
    assert_eq!(task.status, ModelTaskStatus::Failed);
    assert!(task.error.as_deref().unwrap().contains("下载"));
    assert!(models_dir.join("english-rec/rec.onnx.part").exists());
}

#[test]
fn 已安装包扫描为_installed_且不会进入队列() {
    install_all_files(&models_dir, package("comic-detector").unwrap());
    assert_eq!(snapshot(&service.snapshots(), "comic-detector").status, ModelTaskStatus::Installed);
    service.queue("comic-detector").unwrap();
    assert!(service.pending_ids().is_empty());
}
```

- [ ] **Step 2: 运行测试，确认服务尚不存在**

Run: `cargo test --manifest-path src-tauri\Cargo.toml --test model_downloads`

Expected: 编译失败，指出 `model_downloads`、`ModelDownloadService` 与 `ModelTaskStatus` 未定义。

- [ ] **Step 3: 实现串行后台服务与命令**

在 `model_downloads.rs` 建立以下可序列化 DTO，字段采用 camelCase：

```rust
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ModelTaskStatus { NotInstalled, Queued, Downloading, Failed, Installed }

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
```

服务内部持有：目录、`Arc<dyn Fetcher>`、包列表、`Mutex<DownloadState>`、`VecDeque<String>`、每个活跃包的 `CancelToken` 和 `Arc<dyn Fn(Vec<ModelPackageSnapshot>) + Send + Sync>`。`queue(package_id)`：拒绝未知 ID；先用 DFS 以依赖优先顺序展开；跳过已安装或 queued/downloading 项；状态写为 `Queued` 并推送快照。工作器一次只处理一个包，避免多模型同时抢占带宽；Tauri 外层用 `tauri::async_runtime::spawn_blocking` 启动后持续取队列直到为空。

进度回调把当前文件已写字节加上同包已完成文件字节，速度计算为从当前文件开始累计字节 / `Instant::elapsed()`，至少每 100ms 推送一次。成功后状态为 `Installed` 并清空 current/error；`EngineError::Cancelled` 返回 `NotInstalled`，保留分块；其他错误为 `Failed` 并保留可重试状态。`cancel(package_id)` 删除排队项或触发活跃 token；不删除目标与 `.part` 文件。

在 `lib.rs`：

```rust
struct AppState {
    db: Arc<Mutex<Database>>,
    cache_dir: PathBuf,
    models_dir: PathBuf,
    model_downloads: Arc<ModelDownloadService>,
}

#[tauri::command]
fn list_model_packages(state: tauri::State<AppState>) -> Vec<ModelPackageSnapshot> {
    state.model_downloads.snapshots()
}

#[tauri::command]
fn queue_model_package(state: tauri::State<AppState>, package_id: String) -> Result<(), AppError> {
    state.model_downloads.queue(&package_id).map_err(AppError)
}

#[tauri::command]
fn cancel_model_package(state: tauri::State<AppState>, package_id: String) -> Result<(), AppError> {
    state.model_downloads.cancel(&package_id).map_err(AppError)
}
```

在 `.setup` 创建 `Arc<ModelDownloadService>`。使用 `app.handle().clone()` 捕获事件发送器，在每次快照变动时调用 `app_handle.emit("model-download-progress", snapshots)`；导入 `tauri::Emitter`。三个命令加入同一 `generate_handler![]`。服务不访问 SQLite，因此不能在下载过程中持有数据库锁。

- [ ] **Step 4: 运行服务测试，确认通过**

Run: `cargo test --manifest-path src-tauri\Cargo.toml --test model_downloads`

Expected: 依赖顺序、去重、状态扫描、失败可重试与取消测试 PASS。

- [ ] **Step 5: 保持未提交状态**

不要执行 `git add` 或 `git commit`。

### Task 4: 前端模型数据层和下载任务中心

**Files:**
- Modify: `src/lib/domain.ts`
- Create: `src/lib/model-store.ts`
- Create: `src/lib/model-store.test.ts`
- Create: `src/features/tasks/ModelPackageCard.tsx`
- Create: `src/features/tasks/TaskCenterPage.tsx`
- Create: `src/features/tasks/TaskCenterPage.test.tsx`
- Modify: `src/app/theme.css`

**Interfaces:**
- Consumes Task 3 的 camelCase `ModelPackageSnapshot`、三条 Tauri command 与 `model-download-progress` 事件。
- Produces `<TaskCenterPage onOpenLibrary={() => void} />`，供 Task 5 路由使用。

- [ ] **Step 1: 写出会失败的 store 和页面测试**

在 `model-store.test.ts` mock `invoke` 与 `listen`，断言参数和事件解绑：

```ts
it("使用固定 packageId 调用下载和取消命令，并转发进度事件", async () => {
  await modelStore.queuePackage("japanese-ocr");
  expect(mockInvoke).toHaveBeenLastCalledWith("queue_model_package", { packageId: "japanese-ocr" });
  const onSnapshot = vi.fn();
  const stop = await modelStore.subscribe(onSnapshot);
  listener?.({ payload: [downloadingPackage] });
  expect(onSnapshot).toHaveBeenCalledWith([downloadingPackage]);
  await stop();
  expect(unlisten).toHaveBeenCalledTimes(1);
});
```

在 `TaskCenterPage.test.tsx` 提供 `notInstalled`、`downloading`、`failed` mock 快照，覆盖按钮文案和行为：

```tsx
expect(screen.getByRole("heading", { name: "下载与任务" })).toBeInTheDocument();
expect(screen.getByRole("button", { name: "下载 日文漫画 OCR" })).toBeInTheDocument();
fireEvent.click(screen.getByRole("button", { name: "重试 英文漫画 OCR" }));
await waitFor(() => expect(modelStore.queuePackage).toHaveBeenCalledWith("english-ocr"));
fireEvent.click(screen.getByRole("button", { name: "取消 漫画文本检测" }));
expect(modelStore.cancelPackage).toHaveBeenCalledWith("comic-detector");
```

- [ ] **Step 2: 运行前端测试，确认缺少模块而失败**

Run: `pnpm.cmd test -- --run src/lib/model-store.test.ts src/features/tasks/TaskCenterPage.test.tsx`

Expected: FAIL，指出 `model-store`、`TaskCenterPage` 和模型 DTO 尚不存在。

- [ ] **Step 3: 实现 store、卡片与页面**

向 `domain.ts` 加入：

```ts
export type ModelTaskStatus = "notInstalled" | "queued" | "downloading" | "failed" | "installed";
export interface ModelPackageSnapshot {
  id: string; label: string; description: string; status: ModelTaskStatus;
  downloadedBytes: number; totalBytes: number; speedBytesPerSecond: number;
  currentFile?: string; error?: string;
}
```

创建 `model-store.ts`：

```ts
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export const modelStore = {
  listPackages: () => invoke<ModelPackageSnapshot[]>("list_model_packages"),
  queuePackage: (packageId: string) => invoke<void>("queue_model_package", { packageId }),
  cancelPackage: (packageId: string) => invoke<void>("cancel_model_package", { packageId }),
  async subscribe(listener: (snapshots: ModelPackageSnapshot[]) => void) {
    return listen<ModelPackageSnapshot[]>("model-download-progress", event => listener(event.payload));
  },
};
```

`ModelPackageCard` 为 `notInstalled` 渲染 `下载 {label}`，`queued` 渲染禁用的“等待中”，`downloading` 显示进度条、格式化后的 `downloaded / total · speed/s` 和 `取消 {label}`，`failed` 显示 `role="alert"` 的错误及 `重试 {label}`，`installed` 显示“已安装”。所有下载和重试都复用 `onQueue(id)`，取消只使用 `onCancel(id)`。

`TaskCenterPage` 初始调用 `modelStore.listPackages()`，先订阅事件再用 command 刷新一次；卸载时 await unlisten。页面必须：显示 `h2`“下载与任务”；显示按所有快照的 `downloadedBytes` 与 `totalBytes` 计算的“本地模型占用”；按 ID 创建“日漫 OCR”“韩漫 OCR”“欧美漫画 OCR”推荐按钮，分别 queue `japanese-ocr`/`korean-ocr`/`english-ocr`；显示“本地 OCR 模型，不会上传漫画页面”；加载与动作错误均为 `role="alert"`，失败输入不清空现有快照。

给 `theme.css` 增加 `.task-center`、`.task-summary`、`.model-recommendations`、`.model-package-grid`、`.model-package-card`、`.model-download-progress`，沿用现有 `--surface-*`、`--border-subtle`、`--accent`、`--danger` 变量，并在 800px 下改成单列。

- [ ] **Step 4: 运行前端任务中心测试，确认通过**

Run: `pnpm.cmd test -- --run src/lib/model-store.test.ts src/features/tasks/TaskCenterPage.test.tsx`

Expected: Store command/event 与页面全部状态测试 PASS。

- [ ] **Step 5: 保持未提交状态**

不要执行 `git add` 或 `git commit`。

### Task 5: 应用导航与阅读器缺模型联动

**Files:**
- Modify: `src/App.tsx`
- Modify: `src/app/AppShell.tsx`
- Modify: `src/App.test.tsx`
- Modify: `src/features/translation/TranslationHud.tsx`
- Modify: `src/features/translation/translation.test.tsx`
- Modify: `src/features/reader/ReaderPage.tsx`
- Modify: `src/features/reader/ReaderPage.test.tsx`
- Modify: `README.md`

**Interfaces:**
- Consumes Task 2 `package_for_requirement` 的前端等价纯函数和 Task 4 `<TaskCenterPage>`。
- Produces能从库页与阅读器到任务中心的导航；未知 `needsModel.model` 不产生下载操作。

- [ ] **Step 1: 写出会失败的路由与阅读器测试**

在 `App.test.tsx` mock `list_model_packages` 返回空数组，断言任务页可从全局导航打开：

```tsx
render(<App />);
fireEvent.click(screen.getByRole("button", { name: "下载与任务" }));
expect(await screen.findByRole("heading", { name: "下载与任务" })).toBeInTheDocument();
```

在 `translation.test.tsx` 加入：

```tsx
render(<TranslationHud state={{ status: "needsModel", model: "manga-ocr", message: "需要模型" }} {...defaults} onDownloadModel={onDownload} />);
fireEvent.click(screen.getByRole("button", { name: "下载所需模型" }));
expect(onDownload).toHaveBeenCalledWith("manga-ocr");

render(<TranslationHud state={{ status: "needsModel", model: "unknown", message: "需要模型" }} {...defaults} onDownloadModel={onDownload} />);
expect(screen.queryByRole("button", { name: "下载所需模型" })).not.toBeInTheDocument();
```

在 `ReaderPage.test.tsx` 让分析 mock 返回 `{ status: "needsModel", model: "korean-rec", message: "…" }`，传入 `onOpenModelTasks` spy；点击“下载所需模型”后断言 spy 收到 `"korean-ocr"`。

- [ ] **Step 2: 运行测试，确认联动缺失而失败**

Run: `pnpm.cmd test -- --run src/App.test.tsx src/features/translation/translation.test.tsx src/features/reader/ReaderPage.test.tsx`

Expected: FAIL，指出全局任务导航、`onDownloadModel` 或 `onOpenModelTasks` 不存在。

- [ ] **Step 3: 实现路由和安全映射**

在 `ReaderPage.tsx` 导出并使用纯函数：

```ts
export function modelPackageForRequirement(model: string): string | null {
  return ({
    "detector.onnx": "comic-detector", manga-ocr: "japanese-ocr",
    "korean-rec": "korean-ocr", "english-rec": "english-ocr",
  } as Record<string, string>)[model] ?? null;
}
```

为 `ReaderPageProps` 增加 `onOpenModelTasks?: (packageId: string) => void`，透传给 `ReaderView`。`TranslationHud` 增加可选 `onDownloadModel?: (model: string) => void`，且仅当 `needsModel`、回调存在、`modelPackageForRequirement` 返回包 ID 时渲染 `下载所需模型`；点击时传回原始 requirement。`ReaderView` 将 requirement 映射后调用 `onOpenModelTasks(packageId)`。未知 requirement 保留后端报错文本，没有按钮。

将 App view 改为：

```ts
type View = { kind: "library" } | { kind: "tasks"; focusPackageId?: string } | { kind: "reader"; comic: Comic };
```

`AppShell` 增加 `onNavigate?: (section: "library" | "tasks") => void`，在顶部品牌旁渲染两个有 `aria-current="page"` 的按钮“漫画库”“下载与任务”。库页传 `section="library"`，任务页传 `section="tasks"` 并渲染 `<TaskCenterPage focusPackageId={view.focusPackageId} onOpenLibrary={() => setView({ kind: "library" })} />`。打开阅读器时传 `onOpenModelTasks={(packageId) => setView({ kind: "tasks", focusPackageId: packageId })}`。`TaskCenterPage` 接收 `focusPackageId?: string`，将对应卡片加 `data-focused="true"`，但不自动下载。

更新所有既有 Tauri mock，使未关心的 `list_model_packages` 返回 `[]`，避免页面切换的未处理 Promise。更新 README：模型为本地 OCR、首次需用户在“下载与任务”主动下载、支持断点续传/重试、模型来源和 Apache-2.0；明确在线翻译与 API 配置仍未实现。

- [ ] **Step 4: 运行联动测试，确认通过**

Run: `pnpm.cmd test -- --run src/App.test.tsx src/features/translation/translation.test.tsx src/features/reader/ReaderPage.test.tsx`

Expected: 任务导航、缺模型深链与未知模型安全降级 PASS，现有阅读器行为不回归。

- [ ] **Step 5: 保持未提交状态**

不要执行 `git add` 或 `git commit`。

### Task 6: 全量验证与文档真实性检查

**Files:**
- Modify if required by failures only: 上述任务中声明的文件。

**Interfaces:**
- Consumes Tasks 1–5 的 Rust 和前端实现。
- Produces可验证的构建结果；不产生 Git 提交。

- [ ] **Step 1: 运行完整 Rust 测试集**

Run: `cargo test --manifest-path src-tauri\Cargo.toml`

Expected: 所有既有导入、数据库、引擎、翻译测试及新增下载测试 PASS；不访问真实网络。

- [ ] **Step 2: 运行完整前端测试集**

Run: `pnpm.cmd test -- --run`

Expected: 所有现有 UI/状态测试和新增任务中心、阅读器联动测试 PASS。

- [ ] **Step 3: 构建生产前端**

Run: `pnpm.cmd build`

Expected: `tsc && vite build` 成功，且不产生 TypeScript 错误。

- [ ] **Step 4: 检查改动的空白与范围**

Run: `git diff --check -- README.md src src-tauri docs/superpowers/specs/2026-08-07-model-download-task-center-design.md docs/superpowers/plans/2026-08-07-model-download-task-center.md`

Expected: 本阶段文件没有新的空白错误。若仓库另有既存未相关警告，只记录，不修改其文件。

- [ ] **Step 5: 保持未提交状态并交付验证结果**

不要执行 `git add`、`git commit`、创建分支、推送或 Pull Request。最终报告每项实际通过的测试、仍未实现的在线 API 翻译范围，以及所有模型下载均需用户显式触发。
