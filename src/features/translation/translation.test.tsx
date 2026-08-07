import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { OcrBox, PageAnalysis } from "../../lib/domain";
import { CorrectionDrawer } from "./CorrectionDrawer";
import { TranslationHud } from "./TranslationHud";
import { TranslationLayer } from "./TranslationLayer";

const box: OcrBox = {
  id: "box-1",
  text: "こんにちは",
  polygon: [[10, 20], [70, 20], [70, 60], [10, 60]],
  confidence: 0.92,
  language: "ja",
  vertical: true,
};

const analysis: PageAnalysis = {
  width: 100,
  height: 100,
  boxes: [box],
  readingOrder: [box.id],
  bubbleRegions: [],
};

afterEach(cleanup);

describe("translation workspace components", () => {
  it("does not invent translation details for an idle page", () => {
    render(
      <TranslationHud
        state={{ status: "idle" }}
        language="ja"
        onLanguageChange={() => {}}
        onAnalyze={() => {}}
        isAnalyzing={false}
      />,
    );

    expect(screen.getByRole("button", { name: "识别当前页" })).toBeVisible();
    expect(screen.queryByText(/GPT|Token|毫秒/)).not.toBeInTheDocument();
  });

  it("offers a download action only for a missing model when the reader provides one", () => {
    const onDownloadModel = vi.fn();
    render(
      <TranslationHud
        state={{ status: "needsModel", model: "manga-ocr", message: "需要模型" }}
        language="ja"
        onLanguageChange={() => {}}
        onAnalyze={() => {}}
        onDownloadModel={onDownloadModel}
        isAnalyzing={false}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "下载所需模型" }));
    expect(onDownloadModel).toHaveBeenCalledWith("manga-ocr");
  });

  it("selects a bilingual OCR box and shows saved final text only in translated mode", () => {
    const onSelect = vi.fn();
    const { rerender } = render(
      <TranslationLayer
        analysis={analysis}
        displayMode="bilingual"
        corrections={[]}
        selectedBoxId={null}
        onSelect={onSelect}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "校对文本：こんにちは" }));
    expect(onSelect).toHaveBeenCalledWith("box-1");

    rerender(
      <TranslationLayer
        analysis={analysis}
        displayMode="translated"
        corrections={[
          {
            comicId: "comic-1",
            pageIndex: 0,
            boxId: "box-1",
            source: "こんにちは",
            target: "你好",
            updatedAt: "1",
          },
        ]}
        selectedBoxId="box-1"
        onSelect={onSelect}
      />,
    );
    expect(screen.getByText("你好")).toBeVisible();
    expect(screen.queryByText("こんにちは")).not.toBeInTheDocument();
  });

  it("prefers manual correction over a matching machine translation", () => {
    const machine = {
      comicId: "comic-1", pageIndex: 0, boxId: "box-1", ocrSource: "こんにちは",
      target: "机器译文", sourceLanguage: "ja" as const, targetLanguage: "zh-Hans" as const,
      providerModel: "gpt-5", latencyMs: 320, inputTokens: 12, outputTokens: 8, updatedAt: "1",
    };
    const { rerender } = render(
      <TranslationLayer analysis={analysis} displayMode="translated" corrections={[]} translations={[machine]} selectedBoxId={null} onSelect={() => {}} />,
    );
    expect(screen.getByText("机器译文")).toBeVisible();

    rerender(
      <TranslationLayer
        analysis={analysis}
        displayMode="translated"
        corrections={[{ comicId: "comic-1", pageIndex: 0, boxId: "box-1", source: "こんにちは", target: "人工译文", updatedAt: "2" }]}
        translations={[machine]}
        selectedBoxId={null}
        onSelect={() => {}}
      />,
    );
    expect(screen.getByText("人工译文")).toBeVisible();
    expect(screen.queryByText("机器译文")).not.toBeInTheDocument();
  });

  it("does not display a machine translation whose OCR source is stale", () => {
    render(
      <TranslationLayer
        analysis={analysis}
        displayMode="translated"
        corrections={[]}
        translations={[{
          comicId: "comic-1", pageIndex: 0, boxId: "box-1", ocrSource: "旧原文",
          target: "过期译文", sourceLanguage: "ja", targetLanguage: "zh-Hans",
          providerModel: "gpt-5", latencyMs: 320, updatedAt: "1",
        }]}
        selectedBoxId={null}
        onSelect={() => {}}
      />,
    );
    expect(screen.queryByText("过期译文")).not.toBeInTheDocument();
  });

  it("saves the final translation entered in the correction drawer", async () => {
    const onSave = vi.fn().mockResolvedValue(undefined);
    render(
      <CorrectionDrawer
        open
        box={box}
        correction={undefined}
        glossary={[]}
        onClose={() => {}}
        onSave={onSave}
        onAddGlossary={() => {}}
      />,
    );

    fireEvent.change(screen.getByLabelText("最终译文"), { target: { value: "别过来" } });
    fireEvent.click(screen.getByRole("button", { name: "保存校对" }));

    await waitFor(() => {
      expect(onSave).toHaveBeenCalledWith({ source: box.text, target: "别过来" });
    });
  });
});
