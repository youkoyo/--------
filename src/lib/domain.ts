export type SourceKind = "folder" | "archive" | "pdf";

export interface Comic {
  id: string;
  title: string;
  sourcePath: string;
  sourceKind: SourceKind;
  pageCount: number;
  coverPath: string;
  updatedAt: string;
}

export interface ReadingProgress {
  comicId: string;
  pageIndex: number;
  scrollRatio: number;
  updatedAt: string;
}

export interface GlossaryEntry {
  id: string;
  comicId: string;
  source: string;
  target: string;
  createdAt: string;
}

export type SourceLanguage = "ja" | "ko" | "en";

export interface OcrBox {
  id: string;
  text: string;
  polygon: [number, number][];
  confidence: number;
  language: SourceLanguage;
  vertical: boolean;
  bubbleId?: string;
}

export interface PageAnalysis {
  width: number;
  height: number;
  boxes: OcrBox[];
  readingOrder: string[];
  bubbleRegions: [number, number][][];
}

export interface PageCorrection {
  comicId: string;
  pageIndex: number;
  boxId: string;
  source: string;
  target: string;
  updatedAt: string;
}

export type ApiProtocol = "chatCompletions" | "responses";

export interface TranslationSettings {
  baseUrl: string;
  model: string;
  protocol: ApiProtocol;
  autoTranslate: boolean;
  hasKey: boolean;
}

export interface SaveTranslationSettingsInput extends Omit<TranslationSettings, "hasKey"> {
  apiKey?: string;
  clearApiKey: boolean;
}

export interface TranslationConnectionResult {
  model: string;
  protocol: ApiProtocol;
}

export interface PageTranslation {
  comicId: string;
  pageIndex: number;
  boxId: string;
  ocrSource: string;
  target: string;
  sourceLanguage: SourceLanguage;
  targetLanguage: "zh-Hans";
  providerModel: string;
  latencyMs: number;
  inputTokens?: number;
  outputTokens?: number;
  updatedAt: string;
}

export interface PageTranslationResult {
  model: string;
  latencyMs: number;
  inputTokens?: number;
  outputTokens?: number;
}

export type ReaderTranslationState =
  | { status: "unconfigured" }
  | { status: "ready" }
  | { status: "translating" }
  | { status: "complete"; result: PageTranslationResult }
  | { status: "failed"; message: string };

export type PageAnalysisState =
  | { status: "idle" }
  | { status: "ready"; analysis: PageAnalysis }
  | { status: "needsModel"; model: string; message: string }
  | { status: "failed"; message: string };

export type ModelTaskStatus = "notInstalled" | "queued" | "downloading" | "failed" | "installed";

export interface ModelPackageSnapshot {
  id: string;
  label: string;
  description: string;
  status: ModelTaskStatus;
  downloadedBytes: number;
  totalBytes: number;
  speedBytesPerSecond: number;
  currentFile?: string;
  error?: string;
}

export function clampProgress(pageIndex: number, pageCount: number): number {
  if (pageCount <= 0) {
    return 0;
  }
  return Math.min(Math.max(pageIndex, 0), pageCount - 1);
}
