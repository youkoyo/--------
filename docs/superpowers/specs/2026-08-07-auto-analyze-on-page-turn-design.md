# 翻页自动识别 + 自动翻译 + 显示模式记忆 设计

日期：2026-08-07
状态：已获用户批准（口头确认，未提交 Git）

## 背景与问题

阅读器当前翻译链路需要两次手动点击：翻到新页后先点"识别当前页"（本地 OCR），再点"翻译当前页"（在线 API）。每页重复，体验差。

现有机制：

- 翻页时（`comic.id, state.pageIndex` 变化的 effect）只从 SQLite 读缓存，不触发计算；
- "自动翻译"已存在：`analysis ready + autoTranslate 开 + hasKey + 无匹配机器译文 + 指纹未触发` 时自动调 `translatePage`（ReaderPage.tsx 363-370 行）；
- 缺的一环：翻页后自动触发 OCR 识别。

## 已确认的两个决策

1. **自动识别跟随"自动翻译"开关**：设置页"自动翻译新识别页面"开启后，翻页即自动识别 + 自动翻译全自动；关闭则全手动。不新增开关。
2. **显示模式记住手动选择**：进入漫画默认"原图"；手动切到"双语/译文"后翻页保持，不再每页重置为原图。

## 架构

改动全部在前端 `src/features/reader/ReaderPage.tsx` 及其测试 `ReaderPage.test.tsx`。后端零改动：`analyzePage`、`translatePage` 命令原样复用，结果继续走 SQLite 缓存。

## 数据流

1. 翻页 → 现有页面数据加载 effect 读缓存（不变）；
2. 加载结果为 `analysis.status === "idle"` 且 `settings.autoTranslate === true && settings.hasKey === true` → 500ms 防抖后自动调用 `analyzePage(comic.id, pageIndex, sourceLanguage)`：
   - 快速连翻 / 连续模式滚动经过多页：防抖 cleanup 取消未触发请求，只识别最终停留页；
   - 触发过的页记入指纹 ref（`comic.id:pageIndex`），状态刷新、effect 重跑不会重复触发；
   - 指纹只挡自动路径；手动点"识别当前页"不受影响；
3. 识别 `ready` → 现有自动翻译 effect 接力调 `translatePage`（不变）；
4. `needsModel` / 识别失败 / 翻译失败：只显示状态提示，不自动重试（避免失败循环）；
5. 手动按钮（"识别当前页""翻译当前页"）全部保留：重试、换语言后重新识别仍走手动路径。

## 显示模式联动

- `displayMode` 初始化 `"original"`（进入漫画时）；
- 从翻页 effect 的重置列表中移除 `setDisplayMode("original")`；
- 手动切换后翻页保持；新页翻译完成后直接以当前模式显示译文（TranslationLayer 现有逻辑不变）。

## 错误处理

- OCR 失败：`analysisState = failed`，HUD 显示错误，不自动重试；
- 翻译失败：`translationJobState = failed`，HUD 显示"重试翻译"按钮，不自动重试（自动翻译指纹已保证每页只自动一次）；
- 缺模型：`needsModel` 提示 + "下载所需模型"按钮（现状），不自动识别。

## 边界与非目标

- 不持久化显示模式（重新打开漫画恢复"原图"）；
- 不批量预识别前后页（YAGNI，翻到哪识别哪）；
- 不改后端、不改数据库、不改自动翻译既有指纹逻辑；
- 换源语言后的自动重识别不做（换语言属低频，手动点"识别当前页"即可）。

## 测试计划

全部在 `src/features/reader/ReaderPage.test.tsx`，用 vi fake timers 控制 500ms 防抖：

1. 开关开 + 未识别（idle）页 → 翻页后自动调用 analyzePage；
2. 开关关 → 不自动识别；
3. 缺模型（needsModel）页 → 不自动识别、不自动翻译；
4. 已就绪（ready）页 → 不重复识别；
5. 快速连翻多页 → 只识别最终停留页；
6. 切到"双语"后翻页 → 显示模式保持双语；
7. 自动识别就绪后 → 现有自动翻译接力触发（链路集成）。

Rust 端零改动，cargo 测试不受影响。
