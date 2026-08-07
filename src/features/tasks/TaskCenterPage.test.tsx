import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { modelStore } from "../../lib/model-store";
import type { ModelPackageSnapshot } from "../../lib/domain";
import { TaskCenterPage } from "./TaskCenterPage";

vi.mock("../../lib/model-store", () => ({
  modelStore: { listPackages: vi.fn(), queuePackage: vi.fn(), cancelPackage: vi.fn(), subscribe: vi.fn() },
}));

const packages = [
  { id: "comic-detector", label: "漫画文本检测", description: "共享检测", status: "downloading", downloadedBytes: 10, totalBytes: 100, speedBytesPerSecond: 20, currentFile: "detector.onnx" },
  { id: "japanese-ocr", label: "日文漫画 OCR", description: "日文", status: "notInstalled", downloadedBytes: 0, totalBytes: 10, speedBytesPerSecond: 0 },
  { id: "english-ocr", label: "英文漫画 OCR", description: "英文", status: "failed", downloadedBytes: 0, totalBytes: 10, speedBytesPerSecond: 0, error: "网络失败" },
] satisfies ModelPackageSnapshot[];

describe("TaskCenterPage", () => {
  beforeEach(() => {
    vi.mocked(modelStore.listPackages).mockResolvedValue(packages);
    vi.mocked(modelStore.queuePackage).mockResolvedValue();
    vi.mocked(modelStore.cancelPackage).mockResolvedValue();
    vi.mocked(modelStore.subscribe).mockResolvedValue(vi.fn());
  });

  it("renders package states and routes retry and cancel actions", async () => {
    render(<TaskCenterPage />);

    expect(await screen.findByRole("heading", { name: "下载与任务" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "下载 日文漫画 OCR" })).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("网络失败");
    fireEvent.click(screen.getByRole("button", { name: "重试 英文漫画 OCR" }));
    fireEvent.click(screen.getByRole("button", { name: "取消 漫画文本检测" }));

    await waitFor(() => expect(modelStore.queuePackage).toHaveBeenCalledWith("english-ocr"));
    await waitFor(() => expect(modelStore.cancelPackage).toHaveBeenCalledWith("comic-detector"));
  });
});
