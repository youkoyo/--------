# OpenAI 兼容 API 在线翻译交接文档

更新日期：2026-08-07

## 当前状态

“设置页 + OpenAI 兼容 API 在线翻译 + 阅读器翻译状态”功能代码已完成。用户要求直接在当前工作区修改，且**不暂存、不提交、不推送 Git**；该约束始终有效。

实现基于以下已确认方案：用户配置 OpenAI 兼容 Base URL、API Key、模型和协议；OCR 完成后只提交文本框、语言和本作品术语表。阅读器优先显示人工校对，其次是与当前 OCR 原文一致的机器译文。

## 已实现内容

### 后端与安全边界

- `src-tauri/src/credentials.rs`
  - `CredentialStore` 抽象与 `WindowsCredentialStore`。
  - API Key 通过 `keyring` 写入 Windows Credential Manager，service 为 `com.localmanga.reader`，account 为 `translation-api-key`。
  - 密钥未写入 SQLite、Tauri DTO、错误文本或日志。

- `src-tauri/src/database.rs`
  - 新增 `translation_settings`：仅保存 Base URL、模型、协议、自动翻译开关。
  - 新增 `page_translations`：保存机器译文、OCR 原文快照、实际模型、延迟和可选 Token 用量。
  - `PageTranslation.ocr_source` 用于避免 OCR 变化后显示旧机器译文。

- `src-tauri/src/compatible_api.rs`
  - 支持 `chatCompletions` 和 `responses`。
  - Chat Completions 请求 `/chat/completions`；Responses 请求 `/responses`；连接测试请求 `/models`。
  - Base URL 默认要求 HTTPS，只有 `localhost`、`127.0.0.1`、`::1` 可使用 HTTP。
  - 非 2xx、异常 JSON、未知/重复/缺失文本框 ID 都返回不含 Key 的中文错误。

- `src-tauri/src/online_translation.rs`
  - `prepare_translation` 在持有数据库锁时读取 OCR、术语表、配置和 Key。
  - `send_translation` 在数据库锁外执行网络请求。
  - `persist_translation` 重新获取数据库锁后写入机器译文。
  - 不上传漫画图片或文件路径。

- `src-tauri/src/lib.rs`
  - 新增 Tauri 命令：
    - `get_translation_settings`
    - `save_translation_settings`
    - `test_translation_connection`
    - `list_page_translations`
    - `translate_page`
  - 设置查询只返回 `hasKey`，不返回完整 Key。

### 前端

- `src/features/settings/SettingsPage.tsx`
  - Base URL、API Key、模型、协议、自动翻译开关、移除已保存 Key、保存与测试连接。
  - 已保存 Key 显示为密码框占位“已保存，留空不变”；保存后会清空输入框状态。

- `src/App.tsx`、`src/app/AppShell.tsx`、`src/app/navigation.ts`
  - 主导航新增“设置”。
  - 顶部状态只显示“已配置”或“未配置”，不会把“已配置”误标为连接已验证。

- `src/features/reader/ReaderPage.tsx`、`ReaderChrome.tsx`、`TranslationHud.tsx`
  - 阅读器可手动翻译当前页。
  - 自动翻译仅在 OCR 就绪、设置开启、有 Key、且当前 OCR 尚无匹配机器译文时触发。
  - 使用“漫画 ID + 页码 + box ID/原文”指纹防止同一页重复自动请求。
  - HUD 显示未配置、可翻译、翻译中、完成、失败和重试；完成时显示真实模型、耗时、输入/输出 Token，缺失时显示“未提供”。

- `src/features/translation/TranslationLayer.tsx`
  - 覆盖层顺序：**人工校对 > OCR 原文匹配的机器译文 > 不显示**。

### 文档与依赖

- `README.md` 已更新为实际能力与隐私边界。
- `src-tauri/Cargo.toml` 新增 `keyring = "3"`，并为现有 `reqwest` 启用了 `json` feature。
- 设计稿与实施计划：
  - `docs/superpowers/specs/2026-08-07-compatible-api-translation-design.md`
  - `docs/superpowers/plans/2026-08-07-compatible-api-translation.md`

## 测试与验证记录

已通过：

```powershell
pnpm.cmd test -- --run
# 16 个测试文件，74 个测试通过

pnpm.cmd build
# tsc + Vite production build 通过

cargo test --manifest-path src-tauri\Cargo.toml
# 在最终代码完成后曾完整通过；包含兼容协议、凭据、数据库、OCR 与模型下载测试
```

Rust 测试新增覆盖：

- `src-tauri/tests/credentials.rs`
- `src-tauri/tests/compatible_api.rs`
- `src-tauri/tests/online_translation.rs`
- `src-tauri/tests/database.rs` 的设置/机器译文场景

前端新增覆盖：

- `src/lib/api-store.test.ts`
- `src/features/settings/SettingsPage.test.tsx`
- `src/features/translation/translation.test.tsx`
- `src/features/reader/ReaderPage.test.tsx`

## 当前未完成的收尾验证

在最后一次 `cargo fmt` 之后，又执行了一次并行 `cargo test`。Windows 返回 `os error 1455`（页面文件不足），使部分 rlib 元数据文件不完整；这是系统资源问题，不是测试断言失败。随后已单独运行 `engine_integration`，4 个 OCR 端到端测试通过。

为避免并行编译占满页面文件，已开始以下命令，但用户中断了当前对话：

```powershell
cargo test --manifest-path src-tauri\Cargo.toml -j 1
```

恢复工作时请优先完成：

1. 确认没有残留的 `cargo` 或 `rustc` 进程：

   ```powershell
   Get-Process cargo,rustc -ErrorAction SilentlyContinue
   ```

2. 单线程重新执行完整 Rust 测试：

   ```powershell
   cargo test --manifest-path src-tauri\Cargo.toml -j 1
   ```

3. 运行空白检查：

   ```powershell
   git diff --check -- README.md src src-tauri docs
   ```

4. 不要用真实 API Key 运行自动化测试；当前测试全部使用 fake transport/凭据仓储。

## 已知非阻塞警告

- Rust 输出仍会出现既有的 `could not canonicalize path C:\Users\24194` 和 linker messages。
- `src-tauri/tests/engine_integration.rs` 存在既有未使用导入警告：`Path`、`EngineError`。
- 未使用真实 API Key 做端到端联网测试，符合“不在测试中请求真实 API”的约束。用户可在设置页手动保存自己的 Key 后点击“测试连接”。

## 交接注意事项

- 工作树原本就很脏，许多文件在 Git 看来是新增或修改；不要使用 `git reset --hard`、`git checkout --` 或清理用户文件。
- 不要创建提交、暂存或推送。
- 代码和测试文件为 UTF-8；PowerShell 查看中文内容时请使用 `Get-Content -Encoding utf8`。
