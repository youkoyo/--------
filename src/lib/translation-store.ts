import { invoke } from "@tauri-apps/api/core";

import type {
  PageAnalysisState,
  PageCorrection,
  PageTranslation,
  PageTranslationResult,
  SourceLanguage,
} from "./domain";

export interface PageCorrectionInput {
  comicId: string;
  pageIndex: number;
  boxId: string;
  source: string;
  target: string;
}

export const translationStore = {
  getPageAnalysis(comicId: string, pageIndex: number): Promise<PageAnalysisState> {
    return invoke<PageAnalysisState>("get_page_analysis", { comicId, pageIndex });
  },

  analyzePage(
    comicId: string,
    pageIndex: number,
    language: SourceLanguage,
  ): Promise<PageAnalysisState> {
    return invoke<PageAnalysisState>("analyze_page", {
      comicId,
      pageIndex,
      language,
    });
  },

  listPageCorrections(comicId: string, pageIndex: number): Promise<PageCorrection[]> {
    return invoke<PageCorrection[]>("list_page_corrections", { comicId, pageIndex });
  },

  listPageTranslations(comicId: string, pageIndex: number): Promise<PageTranslation[]> {
    return invoke<PageTranslation[]>("list_page_translations", { comicId, pageIndex });
  },

  translatePage(input: {
    comicId: string;
    pageIndex: number;
    sourceLanguage: SourceLanguage;
    targetLanguage: "zh-Hans";
  }): Promise<PageTranslationResult> {
    return invoke<PageTranslationResult>("translate_page", input);
  },

  upsertPageCorrection(input: PageCorrectionInput): Promise<void> {
    return invoke<void>("upsert_page_correction", {
      comicId: input.comicId,
      pageIndex: input.pageIndex,
      boxId: input.boxId,
      source: input.source,
      target: input.target,
    });
  },
};
