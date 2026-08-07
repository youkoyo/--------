import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { ThemeProvider } from "../../app/theme";
import type { Comic } from "../../lib/domain";
import { ReaderChrome } from "./ReaderChrome";

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => `asset://localhost/${path}`,
}));

const comic: Comic = {
  id: "comic-1",
  title: "测试漫画",
  sourcePath: "D:/manga/测试漫画",
  sourceKind: "folder",
  pageCount: 3,
  coverPath: "D:/manga/测试漫画/page-1.jpg",
  updatedAt: "2026-08-07T00:00:00Z",
};

const props = {
  comic,
  pages: ["D:/manga/测试漫画/page-1.jpg", "D:/manga/测试漫画/page-2.jpg", "D:/manga/测试漫画/page-3.jpg"],
  pageIndex: 0,
  pageCount: 3,
  mode: "paged" as const,
  zoom: 100,
  isFullscreen: false,
  controlsVisible: true,
  railOpen: false,
  onBack: vi.fn(),
  onGoToPage: vi.fn(),
  onModeChange: vi.fn(),
  onZoomChange: vi.fn(),
  onToggleFullscreen: vi.fn(),
  onRailOpenChange: vi.fn(),
  onInteract: vi.fn(),
};

describe("ReaderChrome", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  afterEach(cleanup);

  it("keeps the thumbnail rail closed until the user opens it", () => {
    render(
      <ThemeProvider>
        <ReaderChrome {...props} />
      </ThemeProvider>,
    );

    const rail = screen.getByRole("complementary", { name: "页面缩略图" });
    expect(rail).toHaveAttribute(
      "data-open",
      "false",
    );
    expect(rail.querySelectorAll("img")).toHaveLength(0);

    fireEvent.click(screen.getByRole("button", { name: "打开页面缩略图" }));
    expect(props.onRailOpenChange).toHaveBeenCalledWith(true);
  });

  it("navigates to the selected thumbnail page", () => {
    render(
      <ThemeProvider>
        <ReaderChrome {...props} railOpen />
      </ThemeProvider>,
    );

    fireEvent.click(
      within(screen.getByRole("complementary", { name: "页面缩略图" })).getByRole(
        "button",
        { name: "第 2 页" },
      ),
    );
    expect(props.onGoToPage).toHaveBeenCalledWith(1);
  });

  it("reports only current reading state in the HUD", () => {
    render(
      <ThemeProvider>
        <ReaderChrome {...props} />
      </ThemeProvider>,
    );

    expect(screen.getByRole("contentinfo", { name: "阅读状态" })).toHaveTextContent(
      "第 1 / 3 页 · 翻页模式 · 100%",
    );
    expect(screen.queryByText(/GPT|OCR|翻译中/)).not.toBeInTheDocument();
  });
});
