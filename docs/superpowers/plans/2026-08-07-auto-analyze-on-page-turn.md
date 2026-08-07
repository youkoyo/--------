# 翻页自动识别 + 显示模式记忆 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 翻页后自动完成 OCR 识别并接力已有的自动翻译，同时让显示模式（原图/双语/译文）在翻页间保持用户的手动选择。

**Architecture:** 全部改动在前端 `src/features/reader/ReaderPage.tsx` 与其测试；后端零改动。自动识别跟随"自动翻译"开关（`autoTranslate && hasKey`），500ms 防抖 + 指纹防重复；识别 ready 后由现有自动翻译 effect 接力。

**Tech Stack:** React 19 + TypeScript + Vitest + @testing-library/react（jsdom，mockInvoke 全局 mock Tauri 命令）。

**Spec:** `docs/superpowers/specs/2026-08-07-auto-analyze-on-page-turn-design.md`

## Global Constraints

- **不暂存、不提交、不推送 Git**（交接约束）；本计划所有任务以测试通过为终点，无 commit 步骤。
- 不使用真实 API Key、不打真实网络：测试全部走 `mockInvoke`（`@tauri-apps/api/core` 的 mock）。
- 后端（Rust）零改动；`analyze_page` / `translate_page` Tauri 命令签名不变。
- 代码 UTF-8；注释用中文，风格与周边代码一致。
- 测试命令统一为 `pnpm.cmd test -- --run <文件>`（Windows）。

---

### Task 1: 显示模式翻页保持

**Files:**
- Modify: `src/features/reader/ReaderPage.tsx`（翻页 effect，约 180 行处）
- Test: `src/features/reader/ReaderPage.test.tsx`

**Interfaces:**
- Consumes: 现有 `setupWithAnalysis()` 测试基建（渲染 ready 状态阅读器，含"双语"按钮）。
- Produces: 无新接口；行为变化 = `displayMode` 不再随翻页重置。

- [ ] **Step 1: 写失败测试**

在 `describe("ReaderPage", ...)` 内追加（位置：现有"翻页后防抖保存阅读进度"测试之后）：

```tsx
  it("手动切换显示模式后翻页保持，不再重置为原图", async () => {
    await setupWithAnalysis();
    const bilingual = () => screen.getByRole("button", { name: "双语" });
    fireEvent.click(bilingual());
    expect(bilingual()).toHaveAttribute("aria-pressed", "true");

    fireEvent.keyDown(window, { key: "ArrowRight" });
    await screen.findByText("第 2 / 100 页");

    expect(bilingual()).toHaveAttribute("aria-pressed", "true");
  });
```

- [ ] **Step 2: 跑测试确认失败**

Run: `pnpm.cmd test -- --run src/features/reader/ReaderPage.test.tsx`
Expected: FAIL —— 新测试中断言 `aria-pressed` 为 `"true"` 失败（现状翻页 effect 会把 displayMode 重置为 `"original"`，双语按钮变回未按下）。其余测试应全绿。

- [ ] **Step 3: 删除翻页时的 displayMode 重置**

`src/features/reader/ReaderPage.tsx` 翻页加载 effect（约 172-207 行）中，从重置列表删除这一行：

```tsx
    setDisplayMode("original");
```

改动后该 effect 开头为：

```tsx
  useEffect(() => {
    let cancelled = false;
    setAnalysisState({ status: "idle" });
    setCorrections([]);
    setTranslations([]);
    setGlossary([]);
    setTranslationSettings(null);
    setTranslationJobState({ status: "unconfigured" });
    setSelectedBoxId(null);
    setDrawerOpen(false);
    // …其余不变
```

`displayMode` 的初始值仍由 `useState<TranslationDisplayMode>("original")`（约 166 行）在 ReaderView 挂载（进入漫画）时决定，无需改动。

- [ ] **Step 4: 跑测试确认通过**

Run: `pnpm.cmd test -- --run src/features/reader/ReaderPage.test.tsx`
Expected: 全部 PASS（含新测试）。

---

### Task 2: 翻页自动识别（防抖 + 指纹 + 条件）

**Files:**
- Modify: `src/features/reader/ReaderPage.tsx`
- Test: `src/features/reader/ReaderPage.test.tsx`

**Interfaces:**
- Consumes: `translationStore.analyzePage(comicId, pageIndex, language)`（`src/lib/translation-store.ts`，命令 `analyze_page`，参数 `{ comicId, pageIndex, language }`）；Task 1 后的 ReaderPage 现状。
- Produces: `analyzeCurrentPage` 变为 `useCallback`（签名不变，仍无参数、返回 `Promise<void>`）；新增模块级常量 `AUTO_ANALYZE_DEBOUNCE_MS = 500`。

- [ ] **Step 1: 加可配置 mock 路由 helper**

在 `src/features/reader/ReaderPage.test.tsx` 的 `setupWithAnalysis` 函数之后追加：

```tsx
  function routeInvokeAutoAnalyze(options: {
    autoTranslate: boolean;
    hasKey: boolean;
    analysisFor?: (pageIndex: number) => unknown;
  }) {
    mockInvoke.mockImplementation((cmd: string, args?: Record<string, unknown>) => {
      switch (cmd) {
        case "list_pages":
          return Promise.resolve(PAGES);
        case "get_progress":
          return Promise.resolve(null);
        case "save_progress":
          return Promise.resolve();
        case "get_page_analysis":
          return Promise.resolve(
            options.analysisFor?.(Number(args?.pageIndex)) ?? { status: "idle" },
          );
        case "list_page_corrections":
        case "list_page_translations":
        case "list_glossary":
          return Promise.resolve([]);
        case "get_translation_settings":
          return Promise.resolve({
            baseUrl: "https://api.example.test/v1", model: "gpt-5", protocol: "chatCompletions",
            autoTranslate: options.autoTranslate, hasKey: options.hasKey,
          });
        case "analyze_page":
          return Promise.resolve({ status: "ready", analysis: ANALYSIS });
        case "translate_page":
          return Promise.resolve({ model: "gpt-5", latencyMs: 12, inputTokens: null, outputTokens: null });
        default:
          return Promise.reject(new Error(`未 mock 的 Tauri 命令: ${cmd}`));
      }
    });
  }

  async function setupAutoAnalyze(options: Parameters<typeof routeInvokeAutoAnalyze>[0]) {
    routeInvokeAutoAnalyze(options);
    const utils = render(
      <ThemeProvider>
        <ReaderPage comic={COMIC} onBack={() => {}} createObserver={mockObserverFactory} />
      </ThemeProvider>,
    );
    await screen.findByTestId("page-indicator");
    return utils;
  }

  function invokeCallsOf(cmd: string) {
    return mockInvoke.mock.calls.filter((call) => call[0] === cmd);
  }
```

- [ ] **Step 2: 写全部失败测试**

接着 Task 1 的测试之后追加：

```tsx
  it("自动翻译开启且有 Key 时，翻到未识别页会自动识别", async () => {
    await setupAutoAnalyze({ autoTranslate: true, hasKey: true });
    await screen.findByText("尚未分析");
    vi.useFakeTimers();
    try {
      await act(async () => { await vi.advanceTimersByTimeAsync(600); });
      const calls = invokeCallsOf("analyze_page");
      expect(calls).toHaveLength(1);
      expect(calls[0][1]).toMatchObject({ comicId: COMIC.id, pageIndex: 0, language: "ja" });
    } finally {
      vi.useRealTimers();
    }
  });

  it("自动翻译关闭时不自动识别", async () => {
    await setupAutoAnalyze({ autoTranslate: false, hasKey: true });
    await screen.findByText("尚未分析");
    vi.useFakeTimers();
    try {
      await act(async () => { await vi.advanceTimersByTimeAsync(1000); });
      expect(invokeCallsOf("analyze_page")).toHaveLength(0);
    } finally {
      vi.useRealTimers();
    }
  });

  it("未配置 Key 时不自动识别", async () => {
    await setupAutoAnalyze({ autoTranslate: true, hasKey: false });
    await screen.findByText("尚未分析");
    vi.useFakeTimers();
    try {
      await act(async () => { await vi.advanceTimersByTimeAsync(1000); });
      expect(invokeCallsOf("analyze_page")).toHaveLength(0);
    } finally {
      vi.useRealTimers();
    }
  });

  it("已就绪或缺模型的页不自动识别", async () => {
    await setupAutoAnalyze({
      autoTranslate: true,
      hasKey: true,
      analysisFor: (pageIndex) =>
        pageIndex === 0
          ? { status: "ready", analysis: ANALYSIS }
          : { status: "needsModel", model: "manga-ocr", message: "缺少模型" },
    });
    vi.useFakeTimers();
    try {
      await act(async () => { await vi.advanceTimersByTimeAsync(1000); });
      expect(invokeCallsOf("analyze_page")).toHaveLength(0);
      // 翻到缺模型页
      fireEvent.keyDown(window, { key: "ArrowRight" });
      await act(async () => { await vi.advanceTimersByTimeAsync(1000); });
      expect(invokeCallsOf("analyze_page")).toHaveLength(0);
    } finally {
      vi.useRealTimers();
    }
  });

  it("快速连翻只识别最终停留页", async () => {
    await setupAutoAnalyze({ autoTranslate: true, hasKey: true });
    await screen.findByText("尚未分析");
    vi.useFakeTimers();
    try {
      // 100ms 内连翻两页，最终停留在第 3 页（index 2）
      fireEvent.keyDown(window, { key: "ArrowRight" });
      await act(async () => { await vi.advanceTimersByTimeAsync(100); });
      fireEvent.keyDown(window, { key: "ArrowRight" });
      await act(async () => { await vi.advanceTimersByTimeAsync(600); });
      const calls = invokeCallsOf("analyze_page");
      expect(calls).toHaveLength(1);
      expect(calls[0][1]).toMatchObject({ pageIndex: 2 });
    } finally {
      vi.useRealTimers();
    }
  });

  it("自动识别就绪后自动翻译接力触发", async () => {
    await setupAutoAnalyze({ autoTranslate: true, hasKey: true });
    await screen.findByText("尚未分析");
    vi.useFakeTimers();
    try {
      await act(async () => { await vi.advanceTimersByTimeAsync(600); });
      // 冲刷 analyze 完成后的状态更新与自动翻译 effect
      await act(async () => { await Promise.resolve(); });
      await act(async () => { await Promise.resolve(); });
      expect(invokeCallsOf("translate_page")).toHaveLength(1);
    } finally {
      vi.useRealTimers();
    }
  });
```

- [ ] **Step 3: 跑测试确认失败**

Run: `pnpm.cmd test -- --run src/features/reader/ReaderPage.test.tsx`
Expected: 6 个新测试全部 FAIL（`analyze_page` / `translate_page` 调用计数为 0；功能尚未实现）。已有测试保持绿。

- [ ] **Step 4: `analyzeCurrentPage` 改为 `useCallback`**

`src/features/reader/ReaderPage.tsx` 中（约 317-338 行），把 `async function analyzeCurrentPage()` 整体替换为：

```tsx
  const analyzeCurrentPage = useCallback(async () => {
    setIsAnalyzing(true);
    try {
      const next = await translationStore.analyzePage(comic.id, state.pageIndex, sourceLanguage);
      setAnalysisState(next);
      if (next.status === "ready") {
        const [nextCorrections, nextTranslations, nextSettings] = await Promise.all([
          translationStore.listPageCorrections(comic.id, state.pageIndex),
          translationStore.listPageTranslations(comic.id, state.pageIndex),
          apiStore.getSettings(),
        ]);
        setCorrections(nextCorrections);
        setTranslations(nextTranslations);
        setTranslationSettings(nextSettings);
        setTranslationJobState(stateForTranslations(next, nextTranslations, nextSettings));
      }
    } catch (err) {
      setAnalysisState({ status: "failed", message: errorMessage(err) });
    } finally {
      setIsAnalyzing(false);
    }
  }, [comic.id, sourceLanguage, state.pageIndex]);
```

- [ ] **Step 5: 新增自动识别 effect**

在 `analyzeCurrentPage` 定义之后、自动翻译 effect（约 363 行）之前插入：

```tsx
  // 自动识别：自动翻译开启且有 Key 时，翻到未识别页防抖后自动 OCR。
  // 指纹防重复；快速连翻只识别最终停留页；失败/缺模型不自动重试。
  const autoAnalysisKeys = useRef(new Set<string>());
  useEffect(() => {
    if (translationSettings?.autoTranslate !== true || translationSettings.hasKey !== true) return;
    if (analysisState.status !== "idle") return;
    const key = `${comic.id}:${state.pageIndex}`;
    if (autoAnalysisKeys.current.has(key)) return;
    const timer = setTimeout(() => {
      autoAnalysisKeys.current.add(key);
      void analyzeCurrentPage();
    }, AUTO_ANALYZE_DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [analysisState.status, analyzeCurrentPage, comic.id, state.pageIndex, translationSettings]);
```

并在 `SAVE_DEBOUNCE_MS` 常量旁（约 119 行）加：

```tsx
const AUTO_ANALYZE_DEBOUNCE_MS = 500;
```

注意：`autoAnalysisKeys` 若组件中已存在同名 ref（自动翻译用的是 `autoTranslationKeys`，不同名），不要重复声明。

- [ ] **Step 6: 跑测试确认通过**

Run: `pnpm.cmd test -- --run src/features/reader/ReaderPage.test.tsx`
Expected: 全部 PASS（含 6 个新测试与 Task 1 测试）。

---

### Task 3: 全量验证

**Files:**
- 无新增改动；验证 Task 1-2 没有回归。

**Interfaces:**
- Consumes: Task 1-2 的全部产物。
- Produces: 可交付的验证结论。

- [ ] **Step 1: 全量前端测试**

Run: `pnpm.cmd test -- --run`
Expected: 16 个测试文件全部 PASS（74 + 新增 7 个测试）。

- [ ] **Step 2: TypeScript + 生产构建**

Run: `pnpm.cmd build`
Expected: `tsc` 无错误，Vite 构建成功。

- [ ] **Step 3: 向用户汇报，提示重启 app 目验**

说明改动已就绪，需要重启 `pnpm tauri dev`（或等 vite 热更新）后验证：设置页开"自动翻译"→ 翻页自动识别并翻译 → 切双语后翻页保持双语。
