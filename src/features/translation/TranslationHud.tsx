import type { PageAnalysisState, ReaderTranslationState, SourceLanguage } from "../../lib/domain";

export interface TranslationHudProps {
  state: PageAnalysisState;
  language: SourceLanguage;
  isAnalyzing: boolean;
  translationState?: ReaderTranslationState;
  onLanguageChange: (language: SourceLanguage) => void;
  onAnalyze: () => void;
  onTranslate?: () => void;
  onDownloadModel?: (model: string) => void;
}

const LANGUAGE_OPTIONS: Array<{ value: SourceLanguage; label: string }> = [
  { value: "ja", label: "日语" },
  { value: "ko", label: "韩语" },
  { value: "en", label: "英语" },
];

function summaryFor(
  state: PageAnalysisState,
  isAnalyzing: boolean,
  translationState: ReaderTranslationState,
): string {
  if (isAnalyzing) return "正在识别文字";
  switch (state.status) {
    case "idle":
      return "尚未分析";
    case "ready":
      switch (translationState.status) {
        case "unconfigured": return "翻译服务未配置";
        case "ready": return "文字识别完成";
        case "translating": return "正在翻译";
        case "complete": return "翻译完成";
        case "failed": return "翻译失败";
      }
    case "needsModel":
      return "需要本地 OCR 模型";
    case "failed":
      return "文字识别失败";
  }
}

export function TranslationHud({
  state,
  language,
  isAnalyzing,
  translationState = { status: "unconfigured" },
  onLanguageChange,
  onAnalyze,
  onTranslate = () => {},
  onDownloadModel,
}: TranslationHudProps) {
  return (
    <details className="translation-hud" open>
      <summary>{summaryFor(state, isAnalyzing, translationState)}</summary>
      <div className="translation-hud-content">
        <label>
          源语言
          <select
            aria-label="源语言"
            value={language}
            disabled={isAnalyzing}
            onChange={(event) => onLanguageChange(event.target.value as SourceLanguage)}
          >
            {LANGUAGE_OPTIONS.map((option) => (
              <option key={option.value} value={option.value}>
                {option.label}
              </option>
            ))}
          </select>
        </label>
        {state.status === "needsModel" && (
          <p role="alert">
            {state.message}（{state.model}）
          </p>
        )}
        {state.status === "needsModel" && onDownloadModel !== undefined && (
          <button type="button" onClick={() => onDownloadModel(state.model)}>
            下载所需模型
          </button>
        )}
        {state.status === "failed" && <p role="alert">{state.message}</p>}
        {state.status === "ready" && translationState.status === "unconfigured" && (
          <p>请前往设置配置翻译服务</p>
        )}
        {state.status === "ready" && translationState.status === "translating" && <p>正在翻译当前页…</p>}
        {state.status === "ready" && translationState.status === "failed" && (
          <p role="alert">{translationState.message}</p>
        )}
        {state.status === "ready" && translationState.status === "complete" && (
          <p>
            {translationState.result.model} · {translationState.result.latencyMs} ms · {translationState.result.inputTokens ?? "未提供"} / {translationState.result.outputTokens ?? "未提供"} Tokens
          </p>
        )}
        {state.status === "ready" && translationState.status !== "unconfigured" && (
          <button type="button" disabled={translationState.status === "translating"} onClick={onTranslate}>
            {translationState.status === "failed" ? "重试翻译" : translationState.status === "translating" ? "正在翻译" : "翻译当前页"}
          </button>
        )}
        <button type="button" disabled={isAnalyzing} onClick={onAnalyze}>
          {isAnalyzing ? "正在识别" : "识别当前页"}
        </button>
      </div>
    </details>
  );
}
