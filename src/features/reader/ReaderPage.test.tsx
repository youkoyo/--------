import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { ThemeProvider } from "../../app/theme";
import type { Comic, PageAnalysis, PageCorrection, ReadingProgress } from "../../lib/domain";
import { PageStrip } from "./PageStrip";
import { ReaderPage } from "./ReaderPage";

// ---- Mock IntersectionObserver（jsdom 无此 API）----
type IOCallback = (
  entries: Array<Pick<IntersectionObserverEntry, "target" | "isIntersecting">>,
  observer: unknown,
) => void;

class MockIntersectionObserver {
  static instances: MockIntersectionObserver[] = [];
  cb: IOCallback;
  elements = new Set<Element>();

  constructor(cb: IOCallback) {
    this.cb = cb;
    MockIntersectionObserver.instances.push(this);
  }
  observe(el: Element) {
    this.elements.add(el);
  }
  unobserve(el: Element) {
    this.elements.delete(el);
  }
  disconnect() {
    this.elements.clear();
  }
  triggerIntersecting(...indexes: number[]) {
    const entries = [...this.elements].map((el) => ({
      target: el,
      isIntersecting: indexes.includes(
        Number((el as HTMLElement).dataset.pageIndex),
      ),
    }));
    this.cb(entries, this);
  }
}

function mockObserverFactory(cb: IOCallback) {
  return new MockIntersectionObserver(cb) as unknown as IntersectionObserver;
}

const mockInvoke = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
  convertFileSrc: (p: string) => `asset://localhost/${p}`,
}));

const PAGES = Array.from({ length: 100 }, (_, i) => `D:/manga/测试/page-${i + 1}.jpg`);

const ANALYSIS: PageAnalysis = {
  width: 100,
  height: 100,
  boxes: [{
    id: "box-1",
    text: "こんにちは",
    polygon: [[10, 20], [70, 20], [70, 60], [10, 60]],
    confidence: 0.92,
    language: "ja",
    vertical: true,
  }],
  readingOrder: ["box-1"],
  bubbleRegions: [],
};

beforeEach(() => {
  MockIntersectionObserver.instances = [];
  mockInvoke.mockReset();
});
afterEach(cleanup);

describe("PageStrip", () => {
  it("连续模式渲染全部页容器，但初始不渲染任何 img", () => {
    const { container } = render(
      <PageStrip
        pages={PAGES}
        mode="continuous"
        pageIndex={0}
        zoom={100}
        scrollToPage={null}
        onPageChange={() => {}}
        createObserver={mockObserverFactory}
      />,
    );
    expect(container.querySelectorAll("[data-page-index]")).toHaveLength(100);
    expect(container.querySelectorAll("img")).toHaveLength(0);
  });

  it("连续模式仅渲染进入视口的页 img，不渲染全部", () => {
    const { container } = render(
      <PageStrip
        pages={PAGES}
        mode="continuous"
        pageIndex={0}
        zoom={100}
        scrollToPage={null}
        onPageChange={() => {}}
        createObserver={mockObserverFactory}
      />,
    );
    act(() => {
      MockIntersectionObserver.instances[0].triggerIntersecting(0, 1, 2);
    });
    const imgs = container.querySelectorAll("img");
    expect(imgs.length).toBe(3);
    expect(imgs.length).toBeLessThan(10); // 远小于 100
  });

  it("翻页模式只渲染当前页 img", () => {
    const { container } = render(
      <PageStrip
        pages={PAGES}
        mode="paged"
        pageIndex={4}
        zoom={100}
        scrollToPage={null}
        onPageChange={() => {}}
      />,
    );
    const imgs = container.querySelectorAll("img");
    expect(imgs).toHaveLength(1);
    expect(imgs[0]).toHaveAttribute("src", "asset://localhost/D:/manga/测试/page-5.jpg");
  });

  it("原图加载失败时保留页码并显示重试按钮，重试后重新加载", () => {
    const { container } = render(
      <PageStrip
        pages={PAGES.slice(0, 1)}
        mode="paged"
        pageIndex={0}
        zoom={100}
        scrollToPage={null}
        onPageChange={() => {}}
      />,
    );
    fireEvent.error(container.querySelector("img")!);
    expect(screen.getByText(/第 1 页加载失败/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    expect(container.querySelector("img")).not.toBeNull();
  });
});

describe("ReaderPage", () => {
  const COMIC: Comic = {
    id: "comic-1",
    title: "测试漫画",
    sourcePath: "D:/manga/测试",
    sourceKind: "folder",
    pageCount: PAGES.length,
    coverPath: PAGES[0],
    updatedAt: "2026-07-27T00:00:00Z",
  };

  function routeInvoke(saved?: ReadingProgress) {
    mockInvoke.mockImplementation((cmd: string) => {
      switch (cmd) {
        case "list_pages":
          return Promise.resolve(PAGES);
        case "get_progress":
          return Promise.resolve(saved ?? null);
        case "save_progress":
          return Promise.resolve();
        case "get_page_analysis":
          return Promise.resolve({ status: "idle" });
        case "list_page_corrections":
        case "list_page_translations":
        case "list_glossary":
          return Promise.resolve([]);
        case "get_translation_settings":
          return Promise.resolve({
            baseUrl: "https://api.example.test/v1", model: "gpt-5", protocol: "chatCompletions",
            autoTranslate: false, hasKey: false,
          });
        default:
          return Promise.reject(new Error(`未 mock 的 Tauri 命令: ${cmd}`));
      }
    });
  }

  async function setup(options?: { savedPage?: number; onBack?: () => void }) {
    const saved: ReadingProgress | undefined =
      options?.savedPage !== undefined
        ? {
            comicId: COMIC.id,
            pageIndex: options.savedPage,
            scrollRatio: 0.5,
            updatedAt: "2026-07-27T00:00:00Z",
          }
        : undefined;
    routeInvoke(saved);
    const utils = render(
      <ThemeProvider>
        <ReaderPage
          comic={COMIC}
          onBack={options?.onBack ?? (() => {})}
          createObserver={mockObserverFactory}
        />
      </ThemeProvider>,
    );
    // 等待页列表与进度异步加载完成（默认翻页模式，出现工具栏即就绪）
    await screen.findByTestId("page-indicator");
    return utils;
  }

  async function setupWithAnalysis(options?: { hasKey?: boolean }) {
    const corrections: PageCorrection[] = [];
    mockInvoke.mockImplementation((cmd: string, args?: Record<string, unknown>) => {
      switch (cmd) {
        case "list_pages":
          return Promise.resolve(PAGES);
        case "get_progress":
          return Promise.resolve(null);
        case "save_progress":
          return Promise.resolve();
        case "get_page_analysis":
          return Promise.resolve({ status: "ready", analysis: ANALYSIS });
        case "list_page_corrections":
          return Promise.resolve(corrections);
        case "list_page_translations":
        case "list_glossary":
          return Promise.resolve([]);
        case "get_translation_settings":
          return Promise.resolve({
            baseUrl: "https://api.example.test/v1", model: "gpt-5", protocol: "chatCompletions",
            autoTranslate: false, hasKey: options?.hasKey ?? true,
          });
        case "upsert_page_correction":
          corrections.splice(0, corrections.length, {
            comicId: COMIC.id,
            pageIndex: 0,
            boxId: String(args?.boxId),
            source: String(args?.source),
            target: String(args?.target),
            updatedAt: "1",
          });
          return Promise.resolve();
        case "upsert_glossary":
          return Promise.resolve();
        default:
          return Promise.reject(new Error(`未 mock 的 Tauri 命令: ${cmd}`));
      }
    });
    render(
      <ThemeProvider>
        <ReaderPage comic={COMIC} onBack={() => {}} createObserver={mockObserverFactory} />
      </ThemeProvider>,
    );
    await screen.findByTestId("page-indicator");
    await screen.findByRole("button", { name: "双语" });
  }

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

  // 真实定时器下等待指定毫秒（自动识别防抖为 500ms，取 700ms 覆盖）。
  async function sleepMs(ms: number) {
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, ms)); });
  }

  it("翻页模式下键盘左右键翻页，连续模式下不翻页", async () => {
    const { container } = await setup();
    await act(async () => {
      await Promise.resolve();
    });
    // 默认即为翻页模式：只渲染当前页
    expect(container.querySelectorAll(".page-strip img")).toHaveLength(1);
    expect(container.querySelector(".page-strip img")).toHaveAttribute("src", expect.stringContaining("page-1"));

    fireEvent.keyDown(window, { key: "ArrowRight" });
    expect(container.querySelector(".page-strip img")).toHaveAttribute("src", expect.stringContaining("page-2"));
    fireEvent.keyDown(window, { key: "ArrowLeft" });
    expect(container.querySelector(".page-strip img")).toHaveAttribute("src", expect.stringContaining("page-1"));

    // 切到连续模式：键盘不再翻页（页码显示不变）
    fireEvent.click(screen.getByRole("button", { name: "连续模式" }));
    fireEvent.keyDown(window, { key: "ArrowRight" });
    expect(screen.getByTestId("page-indicator")).toHaveTextContent("第 1 / 100 页");
  });

  it("重新打开作品时恢复到保存的页码", async () => {
    const { container } = await setup({ savedPage: 6 });
    expect(container.querySelector(".page-strip img")).toHaveAttribute("src", expect.stringContaining("page-7"));
  });

  it("翻页后防抖保存阅读进度", async () => {
    await setup();
    vi.useFakeTimers();
    try {
      fireEvent.keyDown(window, { key: "ArrowRight" });
      vi.advanceTimersByTime(600);
      const saves = mockInvoke.mock.calls.filter((c) => c[0] === "save_progress");
      expect(saves.length).toBeGreaterThan(0);
      expect(saves[saves.length - 1][1]).toMatchObject({
        comicId: COMIC.id,
        pageIndex: 1,
      });
    } finally {
      vi.useRealTimers();
    }
  });

  it("手动切换显示模式后翻页保持，不再重置为原图", async () => {
    await setupWithAnalysis();
    const bilingual = () => screen.getByRole("button", { name: "双语" });
    fireEvent.click(bilingual());
    expect(bilingual()).toHaveAttribute("aria-pressed", "true");

    fireEvent.keyDown(window, { key: "ArrowRight" });
    await screen.findByText("第 2 / 100 页");

    expect(bilingual()).toHaveAttribute("aria-pressed", "true");
  });

  it("自动翻译开启且有 Key 时，翻到未识别页会自动识别", async () => {
    await setupAutoAnalyze({ autoTranslate: true, hasKey: true });
    await screen.findByText("尚未分析");
    await waitFor(() => expect(invokeCallsOf("analyze_page")).toHaveLength(1), { timeout: 2000 });
    expect(invokeCallsOf("analyze_page")[0][1]).toMatchObject({ comicId: COMIC.id, pageIndex: 0, language: "ja" });
  });

  it("自动翻译关闭时不自动识别", async () => {
    await setupAutoAnalyze({ autoTranslate: false, hasKey: true });
    await screen.findByText("尚未分析");
    await sleepMs(700);
    expect(invokeCallsOf("analyze_page")).toHaveLength(0);
  });

  it("未配置 Key 时不自动识别", async () => {
    await setupAutoAnalyze({ autoTranslate: true, hasKey: false });
    await screen.findByText("尚未分析");
    await sleepMs(700);
    expect(invokeCallsOf("analyze_page")).toHaveLength(0);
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
    await sleepMs(700);
    expect(invokeCallsOf("analyze_page")).toHaveLength(0);
    // 翻到缺模型页
    fireEvent.keyDown(window, { key: "ArrowRight" });
    await sleepMs(700);
    expect(invokeCallsOf("analyze_page")).toHaveLength(0);
  });

  it("快速连翻只识别最终停留页", async () => {
    await setupAutoAnalyze({ autoTranslate: true, hasKey: true });
    await screen.findByText("尚未分析");
    // 100ms 内连翻两页，最终停留在第 3 页（index 2）
    fireEvent.keyDown(window, { key: "ArrowRight" });
    await sleepMs(100);
    fireEvent.keyDown(window, { key: "ArrowRight" });
    await waitFor(() => expect(invokeCallsOf("analyze_page")).toHaveLength(1), { timeout: 2000 });
    expect(invokeCallsOf("analyze_page")[0][1]).toMatchObject({ pageIndex: 2 });
  });

  it("自动识别就绪后自动翻译接力触发", async () => {
    await setupAutoAnalyze({ autoTranslate: true, hasKey: true });
    await screen.findByText("尚未分析");
    await waitFor(() => expect(invokeCallsOf("translate_page")).toHaveLength(1), { timeout: 2000 });
  });

  it("缩放按钮在 10–400% 内调整，100% 为适配视图", async () => {
    const { container } = await setup();
    const img = () => container.querySelector<HTMLImageElement>(".page-strip img")!;
    // 初始 100%：适配——相对可视区容器等比 contain，宽高都不超出、无滚动
    expect(img().style.maxWidth).toBe("100cqw");
    expect(img().style.maxHeight).toBe("100cqh");
    for (let i = 0; i < 20; i += 1) {
      fireEvent.click(screen.getByRole("button", { name: "放大" }));
    }
    expect(img().style.width).toBe("400%");
    expect(img().style.maxHeight).toBe("none");
    for (let i = 0; i < 40; i += 1) {
      fireEvent.click(screen.getByRole("button", { name: "缩小" }));
    }
    expect(img().style.width).toBe("10%");
  });

  it("Ctrl+滚轮连续缩放，普通滚轮不影响缩放", async () => {
    const { container } = await setup();
    await act(async () => {
      await Promise.resolve();
    });
    const img = () => container.querySelector<HTMLImageElement>(".page-strip img")!;
    const root = container.querySelector(".reader-page")!;

    // Ctrl+向上滚（deltaY<0）放大：100 → 120（一格 100 * 0.1 * 2 次）
    fireEvent.wheel(root, { ctrlKey: true, deltaY: -100 });
    expect(img().style.width).toBe("110%");
    fireEvent.wheel(root, { ctrlKey: true, deltaY: -100 });
    expect(img().style.width).toBe("120%");
    // Ctrl+向下滚缩小
    fireEvent.wheel(root, { ctrlKey: true, deltaY: 100 });
    expect(img().style.width).toBe("110%");
    // 无 Ctrl 的滚轮不改变缩放
    fireEvent.wheel(root, { deltaY: 100 });
    expect(img().style.width).toBe("110%");
  });

  it("目录弹层可跳转到指定页", async () => {
    const { container } = await setup();
    fireEvent.click(screen.getByRole("button", { name: "目录" }));
    fireEvent.click(
      within(screen.getByRole("navigation", { name: "目录" })).getByRole(
        "button",
        { name: "第 42 页" },
      ),
    );
    expect(screen.getByTestId("page-indicator")).toHaveTextContent("第 42 / 100 页");
    expect(container.querySelector(".page-strip img")).toHaveAttribute("src", expect.stringContaining("page-42"));
  });

  it("页列表加载失败时显示错误并可返回书库", async () => {
    const onBack = vi.fn();
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "list_pages") return Promise.reject("数据库读取失败");
      if (cmd === "get_progress") return Promise.resolve(null);
      return Promise.reject(new Error(`未 mock 的 Tauri 命令: ${cmd}`));
    });
    render(
      <ThemeProvider>
        <ReaderPage comic={COMIC} onBack={onBack} createObserver={mockObserverFactory} />
      </ThemeProvider>,
    );

    expect(await screen.findByRole("alert")).toHaveTextContent("数据库读取失败");
    fireEvent.click(screen.getByRole("button", { name: "返回书库" }));
    expect(onBack).toHaveBeenCalledTimes(1);
  });

  it("保存校对后可在译文模式显示最终译文", async () => {
    await setupWithAnalysis();

    fireEvent.click(screen.getByRole("button", { name: "双语" }));
    fireEvent.click(screen.getByRole("button", { name: "校对文本：こんにちは" }));
    fireEvent.change(screen.getByLabelText("最终译文"), { target: { value: "你好" } });
    fireEvent.click(screen.getByRole("button", { name: "保存校对" }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith(
        "upsert_page_correction",
        expect.objectContaining({ target: "你好" }),
      );
    });
    await waitFor(() => expect(screen.getByRole("button", { name: "译文" })).not.toBeDisabled());
    fireEvent.click(screen.getByRole("button", { name: "译文" }));
    expect(within(screen.getByLabelText("翻译覆盖层")).getByText("你好")).toBeVisible();
  });

  it("未配置 Key 时保留本地 OCR 并提示前往设置", async () => {
    await setupWithAnalysis({ hasKey: false });

    expect(await screen.findByText("请前往设置配置翻译服务")).toBeVisible();
    expect(mockInvoke.mock.calls.some((call) => call[0] === "translate_page")).toBe(false);
  });

  it("翻译成功后显示真实用量并可切换到机器译文", async () => {
    const translations = [{
      comicId: COMIC.id, pageIndex: 0, boxId: "box-1", ocrSource: "こんにちは", target: "你好",
      sourceLanguage: "ja", targetLanguage: "zh-Hans", providerModel: "gpt-5", latencyMs: 320,
      inputTokens: 12, outputTokens: 8, updatedAt: "1",
    }];
    mockInvoke.mockImplementation((cmd: string) => {
      switch (cmd) {
        case "list_pages": return Promise.resolve(PAGES);
        case "get_progress": return Promise.resolve(null);
        case "get_page_analysis": return Promise.resolve({ status: "ready", analysis: ANALYSIS });
        case "list_page_corrections":
        case "list_glossary": return Promise.resolve([]);
        case "list_page_translations": return Promise.resolve(translations);
        case "get_translation_settings": return Promise.resolve({
          baseUrl: "https://api.example.test/v1", model: "gpt-5", protocol: "chatCompletions",
          autoTranslate: false, hasKey: true,
        });
        case "translate_page": return Promise.resolve({ model: "gpt-5", latencyMs: 320, inputTokens: 12, outputTokens: 8 });
        case "save_progress": return Promise.resolve();
        default: return Promise.reject(new Error(`未 mock 的 Tauri 命令: ${cmd}`));
      }
    });
    render(<ThemeProvider><ReaderPage comic={COMIC} onBack={() => {}} createObserver={mockObserverFactory} /></ThemeProvider>);
    await screen.findByTestId("page-indicator");

    fireEvent.click(await screen.findByRole("button", { name: "翻译当前页" }));
    expect(await screen.findByText("gpt-5 · 320 ms · 12 / 8 Tokens")).toBeVisible();
    expect(screen.getByRole("button", { name: "译文" })).not.toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "译文" }));
    expect(within(screen.getByLabelText("翻译覆盖层")).getByText("你好")).toBeVisible();
  });

  it("开启自动翻译时为新识别页面触发一次翻译", async () => {
    mockInvoke.mockImplementation((cmd: string) => {
      switch (cmd) {
        case "list_pages": return Promise.resolve(PAGES);
        case "get_progress": return Promise.resolve(null);
        case "get_page_analysis": return Promise.resolve({ status: "ready", analysis: ANALYSIS });
        case "list_page_corrections":
        case "list_glossary":
        case "list_page_translations": return Promise.resolve([]);
        case "get_translation_settings": return Promise.resolve({
          baseUrl: "https://api.example.test/v1", model: "gpt-5", protocol: "chatCompletions",
          autoTranslate: true, hasKey: true,
        });
        case "translate_page": return Promise.resolve({ model: "gpt-5", latencyMs: 320 });
        case "save_progress": return Promise.resolve();
        default: return Promise.reject(new Error(`未 mock 的 Tauri 命令: ${cmd}`));
      }
    });
    render(<ThemeProvider><ReaderPage comic={COMIC} onBack={() => {}} createObserver={mockObserverFactory} /></ThemeProvider>);
    await screen.findByTestId("page-indicator");

    await waitFor(() => expect(mockInvoke).toHaveBeenCalledWith("translate_page", {
      comicId: COMIC.id, pageIndex: 0, sourceLanguage: "ja", targetLanguage: "zh-Hans",
    }));
    expect(mockInvoke.mock.calls.filter((call) => call[0] === "translate_page")).toHaveLength(1);
  });
});
