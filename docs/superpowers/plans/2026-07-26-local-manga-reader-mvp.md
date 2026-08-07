# Windows 本地漫画翻译阅读器实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**修订：** 2026-07-26（依据设计文档同日修订：插入 Task 0 双路线架构探针，OCR 管线细化为四段式，新增术语表与跨页上下文，消字改为多档降级，新增模型分发管理）；2026-07-27（Task 0 探针完成，依据决策文档定稿：引擎定为 Rust 进程内 ONNX 为主、Python sidecar 后备，新增 Task 7A 模型 ONNX 化验证）

**Goal:** 交付一个可在 Windows 本地导入、流畅阅读、OCR 识别并通过用户自有大模型 API 翻译漫画的轻量桌面应用。

**Architecture:** Tauri 2 承载 React/TypeScript 阅读器与本地文件访问；Rust 命令维护 SQLite 数据。处理引擎**已定（见 `docs/superpowers/specs/2026-07-26-engine-route-decision.md`）：Rust + ort 进程内 ONNX 推理为主引擎**，与 Tauri 同一二进制；Python sidecar 仅在 manga-ocr/LAMA 的 ONNX 转换验证失败时作为后备启用。前端始终先呈现原始页面，OCR 与翻译通过可取消后台任务及内容哈希缓存逐页补齐。

**Tech Stack:** Tauri 2、React、TypeScript、Vite、Vitest、Rust、SQLite、ONNX Runtime（ort crate）、comic-text-and-bubble-detector（RT-DETR v2，已验证）、manga-ocr/PP-OCR（待 ONNX 化验证）、LAMA 修复模型（待 ONNX 化验证）、OpenAI 兼容 Chat Completions API；后备：Python 3 + PyInstaller sidecar（探针基线保留在 `spikes/python-sidecar/`）。

## Global Constraints

- Windows 是首个且唯一的发布平台；不实现在线漫画抓取、账号同步、EPUB 或多人协作。
- 支持本地图片文件夹、CBZ/ZIP 和 PDF；首版 OCR 源语言为日语、英语、韩语，目标语言为中文。
- 漫画原图、OCR、缓存和校对结果保留本机；默认只把 OCR 文本、命中术语和有限跨页历史发送到翻译 API，整页图像不发送。
- API Key 不写入 SQLite、日志或前端持久化状态；使用 Windows 凭据管理器保存。
- 原文、双语覆盖、仅中文替换必须可切换；替换按"纯色填充 → 修复模型 → 双语覆盖"逐级回退。
- 主题固定为"纸张晨光"白天模式和"蓝调夜航"黑夜模式，并支持跟随系统。
- 阅读功能零模型可用；OCR/消字模型按需下载，下载失败不阻塞阅读。

---

## 交付顺序

本规格拆为五个可以独立验收的阶段。每一阶段结束时都必须可以运行、测试和提交；后续阶段不得破坏已完成的阅读功能。

| 阶段 | 可交付结果 | 主要验证 |
| --- | --- | --- |
| 0. 架构探针 ✅ | 处理引擎路线决策记录（已定：Rust+ONNX 为主） | 双路线最小通路的精度/耗时/体积对比 |
| 1. 阅读器基础 | 本地书库与双主题阅读器 | 图片文件夹导入、连续滚动、进度恢复 |
| 2. 格式与数据层 | CBZ/ZIP、PDF 与 SQLite（含术语表） | 三种导入格式、缩略图、缓存索引 |
| 3. 本地 OCR | 四段式 OCR 管线与文字框 | 不阻塞翻页的日英韩 OCR、阅读顺序正确 |
| 4. 翻译与校对 | API 翻译、多档替换与编辑 | 术语一致性、失败恢复、校对持久化 |

## 计划中的文件结构

- `src/app/`：应用路由、主题和全局状态。
- `src/features/library/`：作品列表、导入入口和书库卡片。
- `src/features/reader/`：页面画布、虚拟列表、工具栏、翻译图层和编辑器。
- `src/features/settings/`：主题、OCR 语言、翻译 API、模型下载与缓存设置。
- `src/lib/`：Tauri 命令调用、类型、错误映射和纯函数。
- `src-tauri/src/`：Rust 命令、SQLite 仓库、导入索引与处理引擎（ONNX 推理、任务队列、模型下载）。
- `src-tauri/src/engine/`：处理引擎模块——检测/分割/OCR 适配器、阅读顺序、图层渲染。
- `tests/`、`src/**/*.test.tsx`、`src-tauri/tests/`：各层独立测试。

## 阶段 0：架构探针

### Task 0: 处理引擎双路线最小探针

**Files:**
- Create: `spikes/python-sidecar/`（最小 Python OCR 进程 + PyInstaller 打包脚本）
- Create: `spikes/rust-onnx/`（Rust + ONNX Runtime/Candle 最小推理）
- Create: `docs/superpowers/specs/2026-07-26-engine-route-decision.md`

**Interfaces:**
- Produces: 一张日文漫画 fixture 页在两条路线下的检测框 + OCR 文本、单页耗时、打包体积、启动耗时对比；书面路线决策。

- [x] 准备三张 fixture 页：竖排日文对白页、英文对白页、韩文对白页（含复杂背景各一）。
- [x] 路线 A：最小 Python 程序用候选检测+OCR 模型处理 fixture，PyInstaller 打包为 exe，由 Tauri 以 shell sidecar 拉起并通过 JSON Lines 拿到结果。
- [x] 路线 B：同一检测模型转 ONNX，Rust 用 ONNX Runtime（或 Candle）加载并推理，Tauri 命令直接返回结果。
- [x] 记录对比：OCR 文本准确度（人工核对）、单页端到端耗时、打包体积、冷启动耗时、依赖安装难度。
- [x] 撰写决策文档并更新本计划中所有 `engine/`/`sidecar/` 相关任务的技术栈描述；提交：`docs: decide processing engine route`。
- [x] **关卡：决策文档落库前，不开始阶段 1 之外的任何引擎相关工作。**（✅ 2026-07-27 决策落库：Rust 进程内 ONNX 为主，sidecar 后备，见 `docs/superpowers/specs/2026-07-26-engine-route-decision.md`）

## 阶段 1：阅读器基础

### Task 1: 初始化 Tauri + React 工程与测试基线

**Files:**
- Create: `package.json`, `vite.config.ts`, `src/main.tsx`, `src/App.tsx`, `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`
- Create: `src/test/setup.ts`, `src/App.test.tsx`

**Interfaces:**
- Produces: `pnpm tauri dev` 启动桌面窗口，`pnpm test` 运行前端测试。

- [ ] 使用 Tauri 官方 React + TypeScript 模板初始化当前空仓库；包管理器选 `pnpm`，应用标识选 `com.localmanga.reader`。
- [ ] 安装 Vitest、Testing Library 与 jsdom，并在 `vite.config.ts` 配置 `test.environment = 'jsdom'`、`test.setupFiles = ['./src/test/setup.ts']`。
- [ ] 先写 `src/App.test.tsx`，断言首屏含有"本地漫画"和"导入漫画"。运行 `pnpm.cmd test -- --run`，预期失败。
- [ ] 实现最小 `App`：标题"本地漫画"、导入按钮、空书库说明。再次运行测试，预期通过。
- [ ] 运行 `pnpm.cmd tauri dev`，确认 Windows 窗口可以打开，再提交：`feat: scaffold Tauri manga reader`。

### Task 2: 建立主题令牌与应用外壳

**Files:**
- Create: `src/app/theme.ts`, `src/app/theme.css`, `src/app/theme.test.ts`
- Modify: `src/App.tsx`, `src/App.test.tsx`

**Interfaces:**
- Consumes: `ThemeName = 'paper' | 'night' | 'system'`。
- Produces: `resolveTheme(preference, systemDark): 'paper' | 'night'` 与 `ThemeProvider`。

- [ ] 先写 `resolveTheme` 的参数化测试：`paper` 恒返回 `paper`，`night` 恒返回 `night`，`system` 按系统深色状态返回对应主题。
- [ ] 实现 `ThemeProvider`，在根节点写入 `data-theme`，并在 CSS 中定义纸张晨光的暖白背景/深褐文字和蓝调夜航的深蓝背景/高对比文字与蓝色强调色。
- [ ] 添加主题切换控件；测试切换后根节点的 `data-theme` 变化且阅读区域不被卸载。
- [ ] 执行 `pnpm.cmd test -- --run` 和 `pnpm.cmd build`；提交：`feat: add paper and night themes`。

### Task 3: 定义作品与阅读进度模型

**Files:**
- Create: `src/lib/domain.ts`, `src/lib/domain.test.ts`, `src/lib/library-store.ts`

**Interfaces:**
```ts
export type SourceKind = 'folder' | 'archive' | 'pdf';
export interface Comic { id: string; title: string; sourcePath: string; sourceKind: SourceKind; pageCount: number; coverPath: string; updatedAt: string; }
export interface ReadingProgress { comicId: string; pageIndex: number; scrollRatio: number; updatedAt: string; }
export interface GlossaryEntry { id: string; comicId: string; source: string; target: string; createdAt: string; }
export function clampProgress(pageIndex: number, pageCount: number): number;
```

- [ ] 先测试 `clampProgress(-1, 12) === 0`、`clampProgress(12, 12) === 11`、正常页码不变。
- [ ] 实现领域类型和纯函数；实现内存版 `LibraryStore`，包含 `upsertComic`、`listComics`、`saveProgress`、`getProgress`、`upsertGlossaryEntry`、`listGlossary`。
- [ ] 测试重复导入相同 `sourcePath` 时更新同一作品而不是生成重复卡片；测试同一作品同一 `source` 词条更新而不是重复；运行测试并提交：`feat: add library domain model`。

### Task 4: 图片文件夹导入与书库界面

**Files:**
- Create: `src/features/library/image-files.ts`, `src/features/library/image-files.test.ts`, `src/features/library/LibraryPage.tsx`, `src/features/library/LibraryPage.test.tsx`
- Modify: `src/App.tsx`, `src-tauri/src/lib.rs`

**Interfaces:**
```ts
export const IMAGE_EXTENSIONS = new Set(['avif','bmp','gif','jpeg','jpg','png','webp']);
export function naturalPageSort(paths: string[]): string[];
export interface ImportResult { comic: Comic; pages: string[]; }
```

- [ ] 先测试自然排序：`page-2.jpg` 在 `page-10.jpg` 前；非图片文件不进入页列表；空目录返回可显示的错误对象。
- [ ] Rust 实现 `#[tauri::command] async fn import_folder(path: String) -> Result<ImportResult, AppError>`：只递归读取允许扩展名，按自然顺序返回绝对路径，封面取第一页；不读取页面字节。
- [ ] React 使用 Tauri dialog 选择目录，调用 `import_folder` 并将成功作品写入 `LibraryStore`；取消选择不显示错误。
- [ ] 在书库展示封面、标题、页数、最近阅读时间；添加导入错误提示并测试它。
- [ ] 用含 `page-1.jpg`、`page-2.jpg`、`page-10.jpg` 的 fixture 运行 Rust 与前端测试；提交：`feat: import image folders into library`。

### Task 5: 流畅阅读器与进度恢复

**Files:**
- Create: `src/features/reader/ReaderPage.tsx`, `src/features/reader/PageStrip.tsx`, `src/features/reader/ReaderToolbar.tsx`, `src/features/reader/reader-reducer.ts`
- Create: `src/features/reader/reader-reducer.test.ts`, `src/features/reader/ReaderPage.test.tsx`

**Interfaces:**
```ts
export type ReadingMode = 'continuous' | 'paged';
export interface ReaderState { pageIndex: number; zoom: number; mode: ReadingMode; isFullscreen: boolean; }
export type ReaderAction = { type: 'goToPage'; pageIndex: number } | { type: 'setZoom'; zoom: number } | { type: 'setMode'; mode: ReadingMode };
export function readerReducer(state: ReaderState, action: ReaderAction): ReaderState;
```

- [ ] 先测试页码边界、缩放限制在 50–250%、连续/翻页模式切换后当前页不变。
- [ ] 实现虚拟化页面条：连续模式仅渲染可视页及其前后两页；翻页模式只渲染当前页。原图加载失败时保留页码并显示重试按钮。
- [ ] 保存 `scrollRatio` 与 `pageIndex`，重新打开作品时恢复到保存位置；写组件测试验证恢复调用。
- [ ] 工具栏提供目录、缩放、模式切换、全屏、主题切换；键盘左右键只在翻页模式改变页面。
- [ ] 在至少 100 个 fixture 页的开发数据中手动连续滚动，确认不渲染全部 `<img>`；运行测试和生产构建；提交：`feat: add performant local reader`。

## 阶段 2：格式与数据层

### Task 6: SQLite 仓库和文件格式适配器

**Files:**
- Create: `src-tauri/src/database.rs`, `src-tauri/src/importers/mod.rs`, `src-tauri/src/importers/archive.rs`, `src-tauri/src/importers/pdf.rs`
- Create: `src-tauri/tests/importers.rs`, `src-tauri/tests/database.rs`
- Modify: `src-tauri/src/lib.rs`, `src/lib/library-store.ts`

**Interfaces:**
```rust
pub trait PageSource { fn page_count(&self) -> usize; fn page_path(&self, index: usize) -> Result<PathBuf, AppError>; }
pub fn import_source(path: &Path) -> Result<ImportedComic, AppError>;
```

- [ ] 先用临时 SQLite 数据库测试作品、页索引、阅读进度、术语表词条的插入、更新、重启后读取。
- [ ] 实现迁移：`comics`、`pages`、`reading_progress`、`task_cache`、`glossary_entries`（`comic_id + source` 唯一）五表，并给 `source_path` 建唯一索引。
- [ ] 用测试 CBZ/ZIP 验证图片条目自然排序并提取到应用缓存目录；用双页 PDF fixture 验证页数与按页渲染。
- [ ] 将前端内存 `LibraryStore` 替换为 Tauri SQLite 命令，确保现有阅读器接口不变。
- [ ] 测试损坏压缩包、加密压缩包、损坏 PDF 都返回可展示的中文错误且不写入半条作品记录；提交：`feat: persist library and import archive formats`。

## 阶段 3：本地 OCR

### Task 7A: 关键模型 ONNX 化验证（关卡）

> 依据决策文档"后续动作"新增。主引擎为 Rust + ort，以下三个模型必须先在 ort 下验证可用；任一验证失败则对应能力回退到 Python sidecar 后备方案（探针基线在 `spikes/python-sidecar/`）。

**Files:**
- Create: `spikes/model-conversion/`（转换脚本与验证报告）
- Modify: `docs/superpowers/specs/2026-07-26-engine-route-decision.md`（追加验证结论）

**Interfaces:**
- Produces: 每个模型的"ort 可用 / 不可用（回退 sidecar）"结论与可复现的验证脚本。

- [ ] manga-ocr → ONNX 转换并在 Rust ort 下推理：用竖排日文 fixture 验证文本准确度（关键路径，日漫 OCR 唯一可用引擎）。
- [ ] 韩语 OCR 权重评估：韩语 PP-OCR（或同级）ONNX 在 ort 下验证韩文 fixture（探针已证明 rapidocr 默认中文权重不覆盖谚文）。
- [ ] LAMA 消字 ONNX 版在 ort 下验证：网点纹理与复杂背景 fixture 上对比修复质量（对照 Koharu 的做法）。
- [ ] 记录各模型在 CPU 上的加载/推理耗时，纳入模型分发清单（Task 10）。
- [ ] **关卡：验证结论落库前，不开始 Task 7 的引擎集成。**

### Task 7: 四段式 OCR 管线、缓存与任务队列

> 进程形态已定：引擎为 `src-tauri` 进程内 Rust 模块（ort crate），无跨进程协议；检测代码直接演化自 `spikes/rust-onnx`（RT-DETR v2 后处理、bubble/text_bubble/text_free 三类别）。仅对 Task 7A 验证失败的模型启用 sidecar 后备。

**Files:**
- Create: `src-tauri/src/engine/mod.rs`, `src-tauri/src/engine/detect.rs`, `src-tauri/src/engine/segment.rs`, `src-tauri/src/engine/ocr.rs`, `src-tauri/src/engine/reading_order.rs`, `src-tauri/src/engine/tasks.rs`, `src-tauri/src/engine/download.rs`
- Create: `src/features/reader/ocr-store.ts`
- Modify: `src-tauri/src/lib.rs`, `src/features/reader/ReaderPage.tsx`

**Interfaces:**
```rust
pub struct OcrRequest { pub page_path: String, pub languages: Vec<String>, pub request_id: String }
pub struct OcrBox { pub id: String, pub text: String, pub polygon: Vec<[f32; 2]>, pub confidence: f32, pub language: String, pub vertical: bool, pub bubble_id: Option<String> }
pub struct PageAnalysis { pub boxes: Vec<OcrBox>, pub reading_order: Vec<String>, pub bubble_regions: Vec<Vec<[f32; 2]>> }
pub fn analyze_page(request: OcrRequest) -> Result<PageAnalysis, EngineError>;
```

- [ ] 先测试管线契约：一条 `analyze_page` 请求只产生一次成功或错误结果；取消请求不得写入缓存。
- [ ] 实现四段式管线：联合检测（RT-DETR：文字块+气泡区域三类别）→ 分割掩码（含竖排判定）→ 分行 OCR 与同气泡合并断句 → 分镜 DAG 阅读顺序（日漫右上起读，韩漫/美漫左上起读）。
- [ ] 实现优先队列：当前页优先级 0，相邻两页优先级 1，其余页优先级 2。
- [ ] OCR 适配器封装：竖排日文走漫画专用 OCR（Task 7A 验证产物），英语/韩语走对应语言的 PP-OCR 类权重；缺少模型时返回"需要下载本地 OCR 模型"的可恢复状态，不崩溃。
- [ ] 实现模型下载管理器：断点续传、进度事件、镜像源切换；下载失败保留分块且不影响阅读。
- [ ] 引擎任务由 Rust tokio 任务承载，向前端发出任务状态事件；sidecar 后备组件仅允许配置文件中声明的二进制。
- [ ] 页面加载后提交当前页和前后两页 OCR；原图必须先显示，OCR 结果只以调试框叠加，绝不阻塞翻页。
- [ ] 用伪 OCR 适配器测试队列顺序和取消；用竖排日文、英文、韩文 fixture 验证阅读顺序正确且结果写入 SQLite 缓存；提交：`feat: add local OCR pipeline`。

## 阶段 4：翻译、图层和校对

### Task 8: OpenAI 兼容翻译、术语上下文与安全设置

**Files:**
- Create: `src/features/settings/TranslationSettings.tsx`, `src/lib/translation-client.ts`, `src/lib/translation-client.test.ts`
- Create: `src-tauri/src/secrets.rs`, `src-tauri/src/translation.rs`

**Interfaces:**
```ts
export interface TranslationConfig { baseUrl: string; model: string; credentialId: string; historyTokenBudget: number; }
export interface TranslationInput { pageId: string; boxes: Array<{ id: string; text: string; language: string }>; glossaryHits: GlossaryEntry[]; history: string; }
export interface TranslationResult { boxId: string; translatedText: string; extractedTerms: Array<{ source: string; target: string }>; }
export async function translatePage(input: TranslationInput): Promise<TranslationResult[]>;
```

- [ ] 先测试请求体只含文本、语言、命中术语与历史文本，不含图片路径、base64 或页面字节。
- [ ] 实现上下文组装：只注入本页原文实际命中的术语条目；跨页历史按 `historyTokenBudget`（默认 2048）截断，用户校对版译文优先，保持历史前缀稳定以命中 prompt 缓存。
- [ ] 翻译响应中的 `extractedTerms` 提示用户确认后写入 `glossary_entries`；用户校对译名时提示"是否加入术语表并全书替换"。
- [ ] Rust 使用 Windows Credential Manager 保存和读取 API Key；SQLite 仅持久化 `credential_id`、`base_url` 和 `model`。
- [ ] 实现 OpenAI 兼容请求、超时、401、429 和网络失败映射；失败不删除 OCR 或已完成译文。
- [ ] 设置页提供连接测试、保存和清除 Key；Key 输入框永不回显已存密钥；提供处理引擎日志查看器与调试信息导出。
- [ ] 预留"翻译整章"批量任务命令，复用同一队列与缓存。
- [ ] 通过 mock HTTP 服务测试成功、鉴权失败、限流重试、缓存命中不重复请求，以及同一角色名连续三页译法一致；提交：`feat: translate OCR text with compatible APIs`。

### Task 9: 译文图层、多档替换与逐框校对

**Files:**
- Create: `src/features/reader/TranslationLayer.tsx`, `src/features/reader/BoxEditor.tsx`, `src/features/reader/display-mode.ts`, `src/features/reader/display-mode.test.ts`
- Create: `src-tauri/src/engine/render.rs`（替换图层渲染：纯色填充/修复/覆盖三档）
- Modify: `src/features/reader/ReaderToolbar.tsx`, `src-tauri/src/database.rs`

**Interfaces:**
```ts
export type DisplayMode = 'original' | 'bilingual' | 'translated';
export type ReplacementTier = 'solid-fill' | 'inpaint' | 'overlay';
export function resolveDisplayMode(requested: DisplayMode, replacementReady: boolean): DisplayMode;
export function chooseReplacementTier(bgVariance: number, inpaintConfidence: number | null): ReplacementTier;
```

- [ ] 先测试 `translated` 在替换图层缺失时解析为 `bilingual`，其他模式保持不变。
- [ ] 先测试 `chooseReplacementTier`：背景方差低于阈值选 `solid-fill`；复杂背景且修复置信度达标选 `inpaint`；否则 `overlay`。
- [ ] 渲染器按档位生成替换图层：纯色填充（气泡内背景近纯色）→ LAMA 类修复（掩码膨胀后修复复杂背景）→ 放弃替换并标记 `replacement_ready = false`，任何情况不修改原图。
- [ ] 嵌字基于原文格式估计：推断字号基线与文字颜色，竖排日文区域译文改横排，溢出时逐档缩小字号。
- [ ] 双语层根据 OCR 多边形定位可编辑中文译文；点击框打开编辑器，保存后立即更新层和 SQLite；编辑器支持撤销/重做与全书搜索替换。
- [ ] 工具栏提供原文、双语、仅中文切换；回退页显示"该页使用双语覆盖"的非阻塞提示。
- [ ] 测试用户校对在重启后优先于机器 OCR/译文，主题切换和阅读位置不被重置；提交：`feat: add translated layers and box editing`。

### Task 10: Windows 打包、端到端验收与性能基线

**Files:**
- Create: `scripts/build-engine.ps1`, `scripts/acceptance.ps1`, `docs/testing/windows-acceptance.md`
- Modify: `src-tauri/tauri.conf.json`, `README.md`

- [ ] 按已定路线打包：引擎随 `src-tauri` 同一二进制，无 sidecar 产物；模型为若干 `.onnx` 文件，首启按需下载（断点续传+镜像源）；同时构建"含全部模型的完整离线安装包"。sidecar 后备组件仅在 Task 7A 判定需要时打包并配置 `bundle.externalBin`。
- [ ] 编写验收脚本，依次导入图片目录、CBZ、PDF，验证打开、进度恢复、OCR 缓存、翻译缓存、术语一致性、三种显示模式、多档替换回退和主题切换。
- [ ] 在长篇 fixture 中验证连续模式最多保留可视页及前后两页；记录首次打开、缓存重开和快速翻页的耗时。
- [ ] 运行 `pnpm.cmd test -- --run`、`cargo test --manifest-path src-tauri/Cargo.toml`（含引擎模块测试）、`pnpm.cmd tauri build`；全部通过后提交：`build: package Windows manga reader MVP`。

## 完成条件

- Windows 安装包能离线打开图片文件夹、CBZ/ZIP 与 PDF，并以默认连续滚动方式流畅阅读。
- 纸张晨光和蓝调夜航主题、阅读进度、缩放、全屏与左右翻页均可用。
- OCR 只在本机执行，翻页不等待它；翻译仅提交 OCR 文本、命中术语与有限历史。
- 同一作品的角色名与专有名词在全书译法一致，术语表可由校对回流。
- 用户可配置兼容 API、编辑文字框（撤销/重做、搜索替换）并在原文/双语/中文显示之间切换，替换失败逐级回退。
- 模型按需下载且失败可续传，阅读功能在零模型状态下可用。
- 所有自动化测试、构建和验收脚本通过，且错误场景不损坏原图、缓存或阅读进度。
