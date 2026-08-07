import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import type { Comic } from "./lib/domain";

const mockInvoke = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
  convertFileSrc: (p: string) => `asset://localhost/${p}`,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
}));

beforeEach(() => {
  mockInvoke.mockReset();
  mockInvoke.mockImplementation((cmd: string) => {
    if (cmd === "list_comics") return Promise.resolve([]);
    return Promise.reject(new Error(`未 mock 的 Tauri 命令: ${cmd}`));
  });
});

afterEach(cleanup);

describe("App", () => {
  it("首屏显示标题、导入按钮与空书库说明", async () => {
    render(<App />);

    expect(
      screen.getByRole("heading", { name: "本地漫画" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "导入文件夹" })).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "导入 CBZ、ZIP 或 PDF" }),
    ).toBeInTheDocument();
    expect(await screen.findByRole("heading", { name: "开始你的漫画库" })).toBeInTheDocument();
  });

  it("默认跟随系统，根节点写入 data-theme", async () => {
    render(<App />);
    await screen.findByRole("heading", { name: "开始你的漫画库" });

    // jsdom 中 matchMedia 不可用，视为系统浅色
    expect(document.documentElement).toHaveAttribute("data-theme", "paper");
  });

  it("切换主题后根节点 data-theme 变化，且阅读区域不被卸载", async () => {
    render(<App />);
    await screen.findByRole("heading", { name: "开始你的漫画库" });

    const reader = screen.getByRole("main");

    fireEvent.click(screen.getByRole("button", { name: "蓝调夜航" }));
    expect(document.documentElement).toHaveAttribute("data-theme", "night");
    expect(screen.getByRole("main")).toBe(reader);

    fireEvent.click(screen.getByRole("button", { name: "纸张晨光" }));
    expect(document.documentElement).toHaveAttribute("data-theme", "paper");
    expect(screen.getByRole("main")).toBe(reader);
  });

  it("从继续阅读卡片进入已保存的阅读位置", async () => {
    const comic: Comic = {
      id: "comic-1",
      title: "测试漫画",
      sourcePath: "D:/manga/测试漫画",
      sourceKind: "folder",
      pageCount: 3,
      coverPath: "D:/manga/测试漫画/page-1.jpg",
      updatedAt: "2026-08-07T00:00:00Z",
    };
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === "list_comics") return Promise.resolve([comic]);
      if (cmd === "get_progress") {
        return Promise.resolve({
          comicId: comic.id,
          pageIndex: 1,
          scrollRatio: 0.5,
          updatedAt: "2026-08-07T00:00:00Z",
        });
      }
      if (cmd === "list_pages") {
        return Promise.resolve([
          "D:/manga/测试漫画/page-1.jpg",
          "D:/manga/测试漫画/page-2.jpg",
          "D:/manga/测试漫画/page-3.jpg",
        ]);
      }
      if (cmd === "save_progress") return Promise.resolve();
      return Promise.reject(new Error(`未知 mock 的 Tauri 命令: ${cmd}`));
    });

    render(<App />);

    fireEvent.click(
      await screen.findByRole("button", { name: "继续阅读《测试漫画》" }),
    );
    expect(await screen.findByRole("contentinfo", { name: "阅读状态" })).toHaveTextContent(
      "第 2 / 3 页",
    );
  });
});
