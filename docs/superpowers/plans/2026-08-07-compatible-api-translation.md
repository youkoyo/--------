# OpenAI 兼容 API 在线翻译 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 让用户安全配置 OpenAI 兼容 API，并在本地 OCR 后翻译当前页文本框、保存真实用量且支持人工校对优先显示。

**Architecture:** Rust 后端保存非敏感设置与页级机器译文，API Key 只经 Windows Credential Manager 读写；兼容客户端用可替换的 HTTP 传输层，分别适配 Chat Completions 与 Responses。Tauri 命令将设置、测试连接和翻译页暴露给前端；设置页维护配置，阅读器负责触发、显示进度并按“校对 > 机器译文 > OCR 原文”的顺序渲染。

**Tech Stack:** Tauri 2、Rust、rusqlite、keyring、reqwest blocking + rustls、React、TypeScript、Vitest、Testing Library。

## Global Constraints

- API Key 只保存在 Windows Credential Manager；不得写入 SQLite、前端状态持久化、日志、错误消息、Tauri 事件或测试快照。
- Base URL 只接受 HTTPS；仅 `localhost`、`127.0.0.1`、`[::1]` 可使用 HTTP。
- 仅发送 OCR 文本框、源/目标语言及本作品术语表；不得上传漫画图片。
- 默认协议为 Chat Completions，并可选 Responses；UI 默认目标语言为 `zh-Hans`。
- 人工校对优先于机器译文；OCR 原文变化时，不显示与其不一致的旧机器译文。
- 对所有 API 失败显示可读中文错误，且不能覆盖已保存的译文或校对。
- 自动翻译只在 OCR 成功且设置开启时触发；无 Key 时保持本地 OCR 可用并提示前往设置。
- 测试不得请求真实 API、不得需要真实 Key、不得执行模型下载。
- 不暂存、提交、推送或修改 Git 历史。

---

## File Structure

- `src-tauri/Cargo.toml`：加入 Windows 凭据库依赖。
- `src-tauri/src/credentials.rs`：封装可替换的 Key 凭据仓储，实际实现访问 Windows Credential Manager。
- `src-tauri/src/database.rs`：迁移、非敏感翻译设置和页级机器译文仓储。
- `src-tauri/src/compatible_api.rs`：URL 校验、Chat Completions / Responses 请求与响应解析、可模拟 HTTP 传输。
- `src-tauri/src/online_translation.rs`：把 OCR、术语表、设置、凭据和兼容客户端编排为一次页翻译。
- `src-tauri/src/lib.rs`：初始化实际凭据/API 客户端并注册 Tauri 命令。
- `src-tauri/tests/database.rs`：验证设置和页译文的持久化、更新与 OCR 原文隔离。
- `src-tauri/tests/compatible_api.rs`：离线验证两种协议、URL 安全限制、Token 与错误脱敏。
- `src-tauri/tests/online_translation.rs`：离线验证 OCR + 术语表到持久化译文的完整服务流。
- `src/lib/domain.ts`：共享 API 设置、机器译文、用量与翻译状态 DTO。
- `src/lib/api-store.ts`：唯一的前端 Tauri 调用入口；不缓存或返回 Key。
- `src/lib/api-store.test.ts`：验证命令名和参数，不记录 Key 值。
- `src/features/settings/SettingsPage.tsx`：配置、保存与连接测试界面。
- `src/features/settings/SettingsPage.test.tsx`：验证保存、掩码占位、错误和测试结果。
- `src/App.tsx`、`src/app/AppShell.tsx`、`src/app/navigation.ts`：设置页路由和真实连接状态。
- `src/lib/translation-store.ts`：添加机器译文读取和当前页翻译命令。
- `src/features/translation/TranslationHud.tsx`、`TranslationLayer.tsx`：显示真实翻译状态与按优先级选择覆盖文字。
- `src/features/reader/ReaderChrome.tsx`、`ReaderPage.tsx`：OCR 后自动/手动翻译、重试和阅读器用量显示。
- `src/features/translation/translation.test.tsx`、`src/features/reader/ReaderPage.test.tsx`：验证显示优先级、未配置/翻译中/失败/完成状态与自动触发。
- `src/app/theme.css`：设置表单及阅读器翻译状态的响应式视觉样式。
- `README.md`：将“API 配置/在线翻译未实现”的现状说明更新为实际能力与本地数据边界。

### Task 1: 安全设置与翻译数据仓储

**Files:**
- Create: `src-tauri/src/credentials.rs`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/database.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/database.rs`
- Test: `src-tauri/tests/credentials.rs`

**Interfaces:**
- Consumes: `crate::import::AppError` 和现有 `Database`。
- Produces: `CredentialStore`, `WindowsCredentialStore`, `TranslationSettings`, `ApiProtocol`, `PageTranslation`, `Database::{get_translation_settings, save_translation_settings, list_page_translations, upsert_page_translations}`。

- [ ] **Step 1: 写出数据库与凭据的失败测试**

在 `src-tauri/tests/database.rs` 添加设置只存非敏感字段、同一文本框译文更新、以及不同 OCR 原文不能被视为当前译文的测试；新增 `src-tauri/tests/credentials.rs`，用内存 fake 验证接口可保存、读取、清除 Key，而不是运行 Windows 凭据库。

```rust
#[test]
fn 页级机器译文按当前_ocr_原文过滤() {
    let (_dir, mut db) = open_temp();
    let comic = db.upsert_comic(&sample_comic("测试", "D:/manga/a")).unwrap();
    db.upsert_page_translations(&[NewPageTranslation {
        comic_id: comic.id.clone(), page_index: 0, box_id: "box-1".into(),
        ocr_source: "旧原文".into(), target: "旧译文".into(),
        source_language: "ja".into(), target_language: "zh-Hans".into(),
        provider_model: "gpt-test".into(), latency_ms: 320,
        input_tokens: Some(12), output_tokens: Some(8),
    }]).unwrap();
    let rows = db.list_page_translations(&comic.id, 0).unwrap();
    assert_eq!(rows[0].ocr_source, "旧原文");
    assert_ne!(rows[0].ocr_source, "新的 OCR 原文");
}
```

- [ ] **Step 2: 运行失败测试确认缺少接口**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test database --test credentials`

Expected: 编译失败，指出 `NewPageTranslation`、`upsert_page_translations` 或 `CredentialStore` 尚未定义。

- [ ] **Step 3: 实现凭据抽象与 SQLite 迁移**

在 `Cargo.toml` 加入 `keyring = "3"`。在 `credentials.rs` 定义固定 service/account 名和不泄漏内容的接口；将 keyring 的任何错误映射成“无法访问系统凭据库，请检查 Windows 凭据管理器”，而不是附带 secret。实现仅在测试内使用的 `MemoryCredentialStore`。

```rust
pub trait CredentialStore: Send + Sync {
    fn api_key(&self) -> Result<Option<String>, AppError>;
    fn save_api_key(&self, value: &str) -> Result<(), AppError>;
    fn clear_api_key(&self) -> Result<(), AppError>;
}

pub struct WindowsCredentialStore;
fn credential_error(_: keyring::Error) -> AppError {
    AppError("无法访问系统凭据库，请检查 Windows 凭据管理器".into())
}

impl CredentialStore for WindowsCredentialStore {
    fn api_key(&self) -> Result<Option<String>, AppError> {
        match Entry::new(SERVICE, ACCOUNT).map_err(credential_error)?.get_password() {
            Ok(key) => Ok(Some(key)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(AppError("无法访问系统凭据库，请检查 Windows 凭据管理器".into())),
        }
    }
    fn save_api_key(&self, value: &str) -> Result<(), AppError> {
        Entry::new(SERVICE, ACCOUNT).map_err(credential_error)?
            .set_password(value).map_err(credential_error)
    }
    fn clear_api_key(&self) -> Result<(), AppError> {
        match Entry::new(SERVICE, ACCOUNT).map_err(credential_error)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(AppError("无法访问系统凭据库，请检查 Windows 凭据管理器".into())),
        }
    }
}
```

向 `MIGRATIONS` 追加：

```sql
CREATE TABLE IF NOT EXISTS translation_settings (
  singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
  base_url TEXT NOT NULL, model TEXT NOT NULL, protocol TEXT NOT NULL,
  auto_translate INTEGER NOT NULL, updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS page_translations (
  comic_id TEXT NOT NULL REFERENCES comics(id) ON DELETE CASCADE,
  page_index INTEGER NOT NULL, box_id TEXT NOT NULL, ocr_source TEXT NOT NULL,
  target TEXT NOT NULL, source_language TEXT NOT NULL, target_language TEXT NOT NULL,
  provider_model TEXT NOT NULL, latency_ms INTEGER NOT NULL,
  input_tokens INTEGER, output_tokens INTEGER, updated_at TEXT NOT NULL,
  PRIMARY KEY (comic_id, page_index, box_id, source_language, target_language)
);
```

`TranslationSettings` 只包含 `base_url`、`model`、`protocol`、`auto_translate`；`PageTranslation` 序列化为 camelCase。`upsert_page_translations` 用事务与 `ON CONFLICT` 同时更新 `ocr_source`、译文、模型、延迟、Token 和更新时间。

- [ ] **Step 4: 运行仓储测试确认通过**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test database --test credentials`

Expected: 所有数据库与 fake 凭据测试通过；测试输出不出现测试 Key 文本。

### Task 2: 可测试的 OpenAI 兼容协议与页翻译服务

**Files:**
- Create: `src-tauri/src/compatible_api.rs`
- Create: `src-tauri/src/online_translation.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/compatible_api.rs`
- Test: `src-tauri/tests/online_translation.rs`

**Interfaces:**
- Consumes: Task 1 的 `CredentialStore`、`Database::{get_translation_settings, list_glossary, upsert_page_translations}`，以及 `translation::get_page_analysis`。
- Produces: `CompatibleApiClient::{test_connection, translate}`, `TranslationRequest`, `TranslationResponse`, `translate_page` 和 `TranslationPageState`。

- [ ] **Step 1: 写协议解析及服务流的失败测试**

用固定的 fake HTTP 传输验证两个响应形态、真实模型和用量解析、HTTPS 校验以及无 Key/未 OCR 的中文错误。fake 仅保存方法、URL、JSON body 与返回的预置 status/body，断言 body 不含图片字段、不含 Key，并包含术语表与文本框 ID。

```rust
#[test]
fn chat_completions_解析译文模型和用量() {
    let body = r#"{"model":"gpt-5","choices":[{"message":{"content":"{\\"translations\\":[{\\"id\\":\\"box-1\\",\\"target\\":\\"你好\\"}]}"}}],"usage":{"prompt_tokens":12,"completion_tokens":8}}"#;
    let response = client_with_body(body).translate(request()).unwrap();
    assert_eq!(response.model, "gpt-5");
    assert_eq!(response.input_tokens, Some(12));
    assert_eq!(response.translations[0].target, "你好");
}
```

- [ ] **Step 2: 运行失败测试确认缺少协议模块**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test compatible_api --test online_translation`

Expected: 编译失败，指出 `compatible_api`、`translate_page` 或相关 DTO 未定义。

- [ ] **Step 3: 实现 URL 安全、两种协议与编排服务**

将 `compatible_api` 拆成不含数据库的纯客户端。`validate_base_url` 用 `reqwest::Url` 解析：协议只可为 `https`，或 host 是 `localhost`/`127.0.0.1`/`[::1]` 时的 `http`。基地址去除尾部 `/` 后分别构造：

```rust
match protocol {
    ApiProtocol::ChatCompletions => format!("{base}/chat/completions"),
    ApiProtocol::Responses => format!("{base}/responses"),
}
```

定义可模拟传输和返回模型：

```rust
pub trait HttpTransport: Send + Sync {
    fn send(&self, method: &str, url: &str, bearer: &str, body: Option<&Value>)
        -> Result<HttpResponse, AppError>;
}
pub struct TranslationRequest { pub source_language: String, pub target_language: String, pub boxes: Vec<TranslationBox>, pub glossary: Vec<GlossaryEntry> }
pub struct TranslationResponse { pub translations: Vec<BoxTranslation>, pub model: String, pub input_tokens: Option<u64>, pub output_tokens: Option<u64> }
```

Chat Completions 请求携带 `model`、system/user messages；Responses 请求携带 `model` 与 `input`。两者都在提示中要求只输出：`{"translations":[{"id":"<box id>","target":"<target>"}]}`。Chat 从 `choices[0].message.content` 取 JSON；Responses 先取 `output_text`，再遍历 `output[].content[].text`。缺少/重复/未知 box ID、空 target、非 2xx 或非 JSON 都返回不含请求头或 Key 的中文错误。`test_connection` 以 `GET {base}/models` 检测授权与可达性。

`online_translation::translate_page` 必须：读取设置与 Key → 获取已缓存 OCR → 读取术语表 → 发送仅包含 boxes 的请求 → 按当前 OCR 原文写入译文。响应只保存 API 回报的模型（缺失时使用配置模型）、用时（`Instant`）与可选 Token。OCR 不存在时返回“请先完成当前页文字识别”；未配置或无 Key 时返回“请前往设置配置翻译服务”。

- [ ] **Step 4: 运行协议与服务离线测试**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test compatible_api --test online_translation`

Expected: 两套协议、URL 规则、脱敏错误、无图片请求、OCR/术语表到 SQLite 的服务流全部通过。

### Task 3: Tauri 设置与翻译命令边界

**Files:**
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/online_translation.rs`

**Interfaces:**
- Consumes: Task 1 的 `WindowsCredentialStore` 和 Task 2 的 `CompatibleApiClient`、`translate_page`。
- Produces: `get_translation_settings`, `save_translation_settings`, `test_translation_connection`, `list_page_translations`, `translate_page` 五个 Tauri 命令及 `TranslationSettingsDto`。

- [ ] **Step 1: 为命令输入/输出定义失败断言**

扩展 `online_translation` 测试，构造 `SaveTranslationSettingsInput`，断言空 `api_key` 不删除现有 Key、`clear_api_key: true` 删除 Key，并且 `get_translation_settings` 只返回 `hasKey: true`，不返回 `apiKey` 字段。

```rust
assert!(serde_json::to_value(dto).unwrap().get("apiKey").is_none());
assert_eq!(dto.has_key, true);
```

- [ ] **Step 2: 运行失败测试确认 DTO/命令辅助函数尚未存在**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test online_translation`

Expected: 编译失败，指出 `SaveTranslationSettingsInput` 或 DTO 构造函数缺失。

- [ ] **Step 3: 将服务安全接入 AppState 与 invoke handler**

向 `AppState` 加入 `credentials: Arc<dyn CredentialStore>` 和 `api_client: Arc<CompatibleApiClient>`，在 `.setup` 中注入 `WindowsCredentialStore` 与真实 reqwest transport。定义命令输入与无 secret 的返回值：

```rust
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveTranslationSettingsInput {
    base_url: String, model: String, protocol: ApiProtocol,
    auto_translate: bool, api_key: Option<String>, clear_api_key: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TranslationSettingsDto {
    base_url: String, model: String, protocol: ApiProtocol,
    auto_translate: bool, has_key: bool,
}
```

保存时先校验 Base URL、模型非空，只有 `api_key` 的非空 trimmed 值才覆盖凭据；`clear_api_key` 才清除。需要网络的 `test_translation_connection` 和 `translate_page` 使用 `tauri::async_runtime::spawn_blocking`，数据库锁只包围读写，不跨网络请求持有。将五个命令加入 `generate_handler!`。

- [ ] **Step 4: 运行全部 Rust 测试**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`

Expected: 所有现有和新增 Rust 测试通过，且没有真实网络请求。

### Task 4: 设置页、导航与真实连接状态

**Files:**
- Create: `src/lib/api-store.ts`
- Create: `src/lib/api-store.test.ts`
- Create: `src/features/settings/SettingsPage.tsx`
- Create: `src/features/settings/SettingsPage.test.tsx`
- Modify: `src/lib/domain.ts`
- Modify: `src/App.tsx`
- Modify: `src/app/AppShell.tsx`
- Modify: `src/app/navigation.ts`
- Modify: `src/app/theme.css`

**Interfaces:**
- Consumes: Task 3 的 `TranslationSettingsDto` 和 `save_translation_settings` / `test_translation_connection`。
- Produces: `apiStore`, `SettingsPage`, `connectionFromSettings`；`AppShell.onNavigate` 支持 `"library" | "tasks" | "settings"`。

- [ ] **Step 1: 写设置存储和页面的失败测试**

在 `api-store.test.ts` mock `invoke`，断言保存调用只传入用户输入而读取设置的 DTO 不含 Key。页面测试 mock `apiStore`，验证：加载后的 Key 输入为密码框且只显示“已保存，留空不变”；保存成功后出现“已保存”；点击“测试连接”显示模型/协议成功信息；失败显示可读错误；HTTP 非本地地址的后端错误可展示。

```tsx
fireEvent.change(screen.getByLabelText("API Key"), { target: { value: "sk-test" } });
fireEvent.click(screen.getByRole("button", { name: "保存设置" }));
await waitFor(() => expect(saveTranslationSettings).toHaveBeenCalledWith(
  expect.objectContaining({ apiKey: "sk-test", clearApiKey: false }),
));
expect(screen.queryByText("sk-test")).not.toBeInTheDocument();
```

- [ ] **Step 2: 运行失败测试确认页面和存储尚未存在**

Run: `pnpm.cmd test -- --run src/lib/api-store.test.ts src/features/settings/SettingsPage.test.tsx`

Expected: 失败，指出模块或设置页尚未定义。

- [ ] **Step 3: 实现前端 DTO、设置页与导航**

在 `domain.ts` 定义：

```ts
export type ApiProtocol = "chatCompletions" | "responses";
export interface TranslationSettings { baseUrl: string; model: string; protocol: ApiProtocol; autoTranslate: boolean; hasKey: boolean; }
export interface SaveTranslationSettingsInput extends Omit<TranslationSettings, "hasKey"> { apiKey?: string; clearApiKey: boolean; }
export interface TranslationConnectionResult { model: string; protocol: ApiProtocol; }
```

`apiStore` 的 `getSettings`、`saveSettings`、`testConnection` 分别 invoke 对应命令，且绝不把 Key 放进 module 级 state。`SettingsPage` 加载一次设置，将 Base URL、模型、协议、自动翻译写入受控表单；Key input 只将当前编辑值提交，保存后立即 `setApiKey("")`。提供一个明确“移除已保存 Key”的 checkbox 对应 `clearApiKey`。设置默认 UI 值为 `https://api.openai.com/v1`、`gpt-5`、`chatCompletions`、关闭自动翻译。

`App` 在首次渲染读取设置，并在 SettingsPage 保存后刷新全局 `TranslationSettings`；`connectionFromSettings` 返回“翻译服务未配置”或“翻译服务已配置”，绝不把“已配置”伪装成已完成网络测试。`AppShell` 增加“设置”导航按钮，`View` 增加 `{ kind: "settings" }`，并将 `onNavigate` 参数扩展为三个 section。CSS 使用现有 `--surface-*`、`--accent`、`--danger`、`--success` token，保持窄屏下单列可用。

- [ ] **Step 4: 运行设置相关前端测试**

Run: `pnpm.cmd test -- --run src/lib/api-store.test.ts src/features/settings/SettingsPage.test.tsx src/app/AppShell.test.tsx`

Expected: 页面保存、测试、错误及三项主导航测试通过；无测试输出记录 Key。

### Task 5: 阅读器翻译动作、显示优先级与自动触发

**Files:**
- Modify: `src/lib/translation-store.ts`
- Modify: `src/lib/translation-store.test.ts`
- Modify: `src/lib/domain.ts`
- Modify: `src/features/translation/TranslationHud.tsx`
- Modify: `src/features/translation/TranslationLayer.tsx`
- Modify: `src/features/translation/translation.test.tsx`
- Modify: `src/features/reader/ReaderChrome.tsx`
- Modify: `src/features/reader/ReaderPage.tsx`
- Modify: `src/features/reader/ReaderPage.test.tsx`
- Modify: `src/app/theme.css`
- Modify: `README.md`

**Interfaces:**
- Consumes: Task 3 的 `list_page_translations` / `translate_page` 与 Task 4 的 `apiStore.getSettings()`。
- Produces: `translationStore::{listPageTranslations, translatePage}`、`PageTranslation`、`ReaderTranslationState`，以及可手动重试和自动翻译的 Reader 行为。

- [ ] **Step 1: 写阅读器与覆盖层的失败测试**

在 `translation.test.tsx` 添加同一 box 同时存在机器译文与校对时显示校对、机器译文的 `ocrSource` 与当前 box 文本不一致时不显示的测试。在 `ReaderPage.test.tsx` 增加四种 stub：无 Key 点“翻译当前页”提示前往设置；翻译中禁用重复按钮；成功后 HUD 显示实际模型、`320 ms`、`12 / 8 Tokens` 并启用“译文”；失败后保留旧译文并有“重试翻译”。再加 OCR 成功且 `autoTranslate: true` 时触发一次 `translate_page` 的测试。

```tsx
render(<TranslationLayer analysis={analysis} displayMode="translated"
  corrections={[manual("box-1", "人工译文")]} translations={[machine("box-1", "机器译文", "こんにちは")]}
  selectedBoxId={null} onSelect={() => {}} />);
expect(screen.getByText("人工译文")).toBeVisible();
expect(screen.queryByText("机器译文")).not.toBeInTheDocument();
```

- [ ] **Step 2: 运行失败测试确认缺少机器译文流**

Run: `pnpm.cmd test -- --run src/features/translation/translation.test.tsx src/features/reader/ReaderPage.test.tsx src/lib/translation-store.test.ts`

Expected: 失败，指出 `translations` props、`translatePage` 或新的 HUD 状态尚未定义。

- [ ] **Step 3: 实现前端翻译状态和显示顺序**

`translationStore` 增加：

```ts
listPageTranslations(comicId: string, pageIndex: number): Promise<PageTranslation[]>;
translatePage(input: { comicId: string; pageIndex: number; sourceLanguage: SourceLanguage; targetLanguage: "zh-Hans" }): Promise<PageTranslationResult>;
```

在 `TranslationLayer` 先把当前 `analysis.boxes` 建立 source 映射，再按以下精确规则选 text：

```ts
const manual = correctionsByBox.get(box.id)?.target.trim();
const machine = translationsByBox.get(box.id);
const text = manual || (machine?.ocrSource === box.text ? machine.target.trim() : "");
```

`ReaderPage` 在切页时并行读取 OCR、校对、术语表、机器译文和设置；分析成功后，当 `autoTranslate && hasKey` 为真且页面尚未有匹配当前 OCR 的机器译文时调用相同的 `translateCurrentPage`。手动按钮调用同一函数。开始时状态为 `translating`，成功时保存 `PageTranslationResult` 并刷新译文，失败时状态为 `failed` 且不清空列表；状态中保留模型、延迟和可选 Token。`TranslationHud` 根据状态显示“未配置 / 可翻译 / 正在翻译 / 翻译完成 / 翻译失败”，提供“翻译当前页”或“重试翻译”，真实返回时显示模型、延迟、输入/输出 Token，缺失用量显示“未提供”。保留既有“识别当前页”和缺模型下载入口。

在 README 更新能力说明、联网边界和凭据边界：OCR 模型仍由本地任务中心下载；在线翻译是用户配置的兼容 API，漫画图片不离开设备，Key 不保存在项目数据库。

- [ ] **Step 4: 运行全量验证并进行静态检查**

Run: `pnpm.cmd test -- --run`

Expected: 所有前端测试通过。

Run: `pnpm.cmd build`

Expected: Vite production build 成功。

Run: `cargo test --manifest-path src-tauri/Cargo.toml`

Expected: 所有 Rust 测试通过。

Run: `git diff --check -- README.md src src-tauri docs/superpowers`

Expected: 无空白错误；仅允许不改变文件内容的行尾提示。
