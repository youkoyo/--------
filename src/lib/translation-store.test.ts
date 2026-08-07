import { describe, expect, it, vi } from "vitest";

const mockInvoke = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
}));

import { translationStore } from "./translation-store";

describe("translationStore", () => {
  it("passes page identity and selected language to analyze_page", async () => {
    mockInvoke.mockResolvedValue({
      status: "needsModel",
      model: "detector.onnx",
      message: "需要下载本地 OCR 模型",
    });

    await expect(translationStore.analyzePage("comic-1", 4, "ko")).resolves.toMatchObject({
      status: "needsModel",
    });
    expect(mockInvoke).toHaveBeenCalledWith("analyze_page", {
      comicId: "comic-1",
      pageIndex: 4,
      language: "ko",
    });
  });

  it("passes page identity and languages to translate_page", async () => {
    mockInvoke.mockResolvedValue({ model: "gpt-5", latencyMs: 320 });

    await translationStore.translatePage({
      comicId: "comic-1",
      pageIndex: 4,
      sourceLanguage: "ja",
      targetLanguage: "zh-Hans",
    });

    expect(mockInvoke).toHaveBeenLastCalledWith("translate_page", {
      comicId: "comic-1",
      pageIndex: 4,
      sourceLanguage: "ja",
      targetLanguage: "zh-Hans",
    });
  });
});
