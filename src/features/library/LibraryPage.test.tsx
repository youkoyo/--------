import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Comic, ReadingProgress } from "../../lib/domain";
import { ComicCard } from "./ComicCard";
import { EmptyLibrary } from "./EmptyLibrary";
import { LibraryPage } from "./LibraryPage";

const mockOpen = vi.fn();
const mockInvoke = vi.fn();

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (...args: unknown[]) => mockOpen(...args),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
  convertFileSrc: (p: string) => `asset://localhost/${p}`,
}));

const COMIC: Comic = {
  id: "comic-1",
  title: "测试漫画",
  sourcePath: "D:/manga/测试漫画",
  sourceKind: "folder",
  pageCount: 3,
  coverPath: "D:/manga/测试漫画/page-1.jpg",
  updatedAt: "2026-07-27T00:00:00Z",
};

const IMPORT_RESULT = {
  comic: COMIC,
  pages: [
    "D:/manga/测试漫画/page-1.jpg",
    "D:/manga/测试漫画/page-2.jpg",
    "D:/manga/测试漫画/page-10.jpg",
  ],
};

/** 按命令名路由 invoke；import_source 成功后书库刷新能看到新卡片 */
function routeInvoke(state: { comics: Comic[] }) {
  mockInvoke.mockImplementation((cmd: string) => {
    switch (cmd) {
      case "list_comics":
        return Promise.resolve(state.comics);
      case "import_source":
        state.comics = [COMIC];
        return Promise.resolve(IMPORT_RESULT);
      case "get_progress":
        return Promise.resolve(null);
      default:
        return Promise.reject(new Error(`未 mock 的 Tauri 命令: ${cmd}`));
    }
  });
}

describe("LibraryPage", () => {
  beforeEach(() => {
    mockOpen.mockReset();
    mockInvoke.mockReset();
  });

  afterEach(cleanup);

  it("空书库提供两种导入路径和格式说明", () => {
    render(
      <EmptyLibrary
        importing={false}
        onImportFolder={vi.fn()}
        onImportFile={vi.fn()}
      />,
    );

    expect(screen.getAllByRole("button", { name: "导入文件夹" })).toHaveLength(1);
    expect(screen.getByRole("button", { name: "导入文件夹" })).toBeEnabled();
    expect(
      screen.getByRole("button", { name: "导入 CBZ、ZIP 或 PDF" }),
    ).toBeEnabled();
    expect(screen.getByText(/支持图片文件夹、CBZ、ZIP 和 PDF/)).toBeVisible();
  });

  it("作品卡片展示准确的继续阅读进度", () => {
    const progress: ReadingProgress = {
      comicId: COMIC.id,
      pageIndex: 1,
      scrollRatio: 0.5,
      updatedAt: "2026-07-27T00:00:00Z",
    };

    render(<ComicCard item={{ comic: COMIC, progress }} onOpen={vi.fn()} />);

    expect(screen.getByText("读到第 2 / 3 页")).toBeVisible();
    expect(
      screen.getByRole("button", { name: "从卡片继续阅读《测试漫画》" }),
    ).toBeVisible();
  });

  it("挂载时从 SQLite 加载书库列表", async () => {
    routeInvoke({ comics: [COMIC] });
    render(<LibraryPage />);

    expect(await screen.findByText("测试漫画")).toBeInTheDocument();
    expect(screen.getByText("共 3 页")).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "测试漫画 封面" })).toHaveAttribute(
      "src",
      "asset://localhost/D:/manga/测试漫画/page-1.jpg",
    );
    expect(mockInvoke).toHaveBeenCalledWith("list_comics");
  });

  it("书库为空时显示空库说明", async () => {
    routeInvoke({ comics: [] });
    render(<LibraryPage />);

    await waitFor(() => expect(mockInvoke).toHaveBeenCalledWith("list_comics"));
    expect(screen.getByRole("heading", { name: "开始你的漫画库" })).toBeInTheDocument();
  });

  it("导入文件夹成功后刷新列表并展示卡片", async () => {
    routeInvoke({ comics: [] });
    mockOpen.mockResolvedValue("D:/manga/测试漫画");
    render(<LibraryPage />);

    fireEvent.click(screen.getByRole("button", { name: "导入文件夹" }));

    expect(await screen.findByText("测试漫画")).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "开始你的漫画库" })).not.toBeInTheDocument();
    expect(mockOpen).toHaveBeenCalledWith(
      expect.objectContaining({ directory: true }),
    );
    expect(mockInvoke).toHaveBeenCalledWith("import_source", {
      path: "D:/manga/测试漫画",
    });
  });

  it("导入 CBZ/PDF 按钮走文件对话框并过滤扩展名", async () => {
    routeInvoke({ comics: [] });
    mockOpen.mockResolvedValue(null);
    render(<LibraryPage />);

    fireEvent.click(screen.getByRole("button", { name: "导入 CBZ、ZIP 或 PDF" }));

    await waitFor(() =>
      expect(mockOpen).toHaveBeenCalledWith(
        expect.objectContaining({
          directory: false,
          multiple: false,
          filters: [
            { name: "漫画压缩包 / PDF", extensions: ["cbz", "zip", "pdf"] },
          ],
        }),
      ),
    );
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "import_source",
      expect.anything(),
    );
  });

  it("取消选择时不显示错误也不发起导入", async () => {
    routeInvoke({ comics: [] });
    mockOpen.mockResolvedValue(null);
    render(<LibraryPage />);

    fireEvent.click(screen.getByRole("button", { name: "导入文件夹" }));

    await waitFor(() => expect(mockOpen).toHaveBeenCalled());
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "import_source",
      expect.anything(),
    );
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("目录对话框本身失败时显示错误而非静默", async () => {
    routeInvoke({ comics: [] });
    mockOpen.mockRejectedValue(new Error("dialog 权限未配置"));
    render(<LibraryPage />);

    fireEvent.click(screen.getByRole("button", { name: "导入文件夹" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "dialog 权限未配置",
    );
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "import_source",
      expect.anything(),
    );
  });

  it("导入失败时显示可读错误提示", async () => {
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "list_comics") return Promise.resolve([]);
      if (cmd === "import_source") {
        return Promise.reject("该文件夹里没有可导入的图片：D:/manga/空目录");
      }
      return Promise.reject(new Error(`未 mock 的 Tauri 命令: ${cmd}`));
    });
    mockOpen.mockResolvedValue("D:/manga/空目录");
    render(<LibraryPage />);

    fireEvent.click(screen.getByRole("button", { name: "导入文件夹" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "该文件夹里没有可导入的图片",
    );
    expect(screen.getByRole("heading", { name: "开始你的漫画库" })).toBeInTheDocument();
  });

  it("点击开始阅读回调 onOpenComic 并携带作品", async () => {
    const onOpenComic = vi.fn();
    routeInvoke({ comics: [COMIC] });
    render(<LibraryPage onOpenComic={onOpenComic} />);

    fireEvent.click(
      await screen.findByRole("button", { name: "开始阅读《测试漫画》" }),
    );

    expect(onOpenComic).toHaveBeenCalledTimes(1);
    expect(onOpenComic).toHaveBeenCalledWith(COMIC);
  });
});
