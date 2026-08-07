import { useCallback, useEffect, useReducer, useRef, useState } from "react";

import type {
  Comic,
  GlossaryEntry,
  PageAnalysisState,
  PageCorrection,
  PageTranslation,
  ReaderTranslationState,
  ReadingProgress,
  SourceLanguage,
  TranslationSettings,
} from "../../lib/domain";
import { apiStore } from "../../lib/api-store";
import { libraryStore } from "../../lib/library-store";
import { translationStore } from "../../lib/translation-store";
import { CorrectionDrawer } from "../translation/CorrectionDrawer";
import { TranslationLayer, type TranslationDisplayMode } from "../translation/TranslationLayer";
import { PageStrip } from "./PageStrip";
import { ReaderChrome } from "./ReaderChrome";
import { readerReducer, type ReaderState } from "./reader-reducer";

export interface ReaderPageProps {
  comic: Comic;
  onBack: () => void;
  onOpenModelTasks?: (packageId: string) => void;
  /** 透传给 PageStrip 的观察器工厂（测试注入用） */
  createObserver?: Parameters<typeof PageStrip>[0]["createObserver"];
}

function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

function hasCurrentMachineTranslations(
  analysis: PageAnalysisState,
  translations: readonly PageTranslation[],
): boolean {
  return analysis.status === "ready" && analysis.analysis.boxes.length > 0 && analysis.analysis.boxes.every((box) =>
    translations.some((translation) => translation.boxId === box.id && translation.ocrSource === box.text && translation.target.trim().length > 0),
  );
}

function stateForTranslations(
  analysis: PageAnalysisState,
  translations: readonly PageTranslation[],
  settings: TranslationSettings | null,
): ReaderTranslationState {
  if (settings?.hasKey !== true) return { status: "unconfigured" };
  if (!hasCurrentMachineTranslations(analysis, translations)) return { status: "ready" };
  const translation = translations[0];
  return {
    status: "complete",
    result: {
      model: translation.providerModel,
      latencyMs: translation.latencyMs,
      inputTokens: translation.inputTokens,
      outputTokens: translation.outputTokens,
    },
  };
}

/** 阅读页：挂载时从 SQLite 加载页列表与阅读进度。 */
export function ReaderPage({ comic, onBack, onOpenModelTasks, createObserver }: ReaderPageProps) {
  const [loaded, setLoaded] = useState<{
    pages: string[];
    progress?: ReadingProgress;
  } | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    Promise.all([
      libraryStore.listPages(comic.id),
      libraryStore.getProgress(comic.id),
    ])
      .then(([pages, progress]) => {
        if (!cancelled) setLoaded({ pages, progress });
      })
      .catch((err) => {
        if (!cancelled) setLoadError(errorMessage(err));
      });
    return () => {
      cancelled = true;
    };
  }, [comic.id]);

  if (loadError !== null) {
    return (
      <div className="reader-page">
        <p role="alert">{loadError}</p>
        <button type="button" onClick={onBack}>
          返回书库
        </button>
      </div>
    );
  }
  if (loaded === null) {
    return (
      <div className="reader-page">
        <p>正在加载…</p>
      </div>
    );
  }
  return (
    <ReaderView
      comic={comic}
      pages={loaded.pages}
      initialProgress={loaded.progress}
      onBack={onBack}
      onOpenModelTasks={onOpenModelTasks}
      createObserver={createObserver}
    />
  );
}

const SAVE_DEBOUNCE_MS = 500;
const AUTO_ANALYZE_DEBOUNCE_MS = 500;
const CHROME_HIDE_DELAY_MS = 2200;

interface ReaderViewProps {
  comic: Comic;
  pages: string[];
  initialProgress?: ReadingProgress;
  onBack: () => void;
  onOpenModelTasks?: (packageId: string) => void;
  createObserver?: Parameters<typeof PageStrip>[0]["createObserver"];
}

function ReaderView({
  comic,
  pages,
  initialProgress,
  onBack,
  onOpenModelTasks,
  createObserver,
}: ReaderViewProps) {
  const [state, dispatch] = useReducer(readerReducer, undefined, () => {
    const initial: ReaderState = {
      pageIndex: initialProgress?.pageIndex ?? 0,
      pageCount: pages.length,
      zoom: 100,
      mode: "paged",
      isFullscreen: false,
    };
    return initial;
  });
  // 恢复阅读位置：初次挂载时请求滚动到保存页
  const [scrollToPage, setScrollToPage] = useState<number | null>(() =>
    initialProgress !== undefined && initialProgress.pageIndex > 0
      ? initialProgress.pageIndex
      : null,
  );
  const saveTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const chromeTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [controlsVisible, setControlsVisible] = useState(true);
  const [railOpen, setRailOpen] = useState(false);
  const [analysisState, setAnalysisState] = useState<PageAnalysisState>({ status: "idle" });
  const [corrections, setCorrections] = useState<PageCorrection[]>([]);
  const [translations, setTranslations] = useState<PageTranslation[]>([]);
  const [glossary, setGlossary] = useState<GlossaryEntry[]>([]);
  const [translationSettings, setTranslationSettings] = useState<TranslationSettings | null>(null);
  const [translationJobState, setTranslationJobState] = useState<ReaderTranslationState>({ status: "unconfigured" });
  const [sourceLanguage, setSourceLanguage] = useState<SourceLanguage>("ja");
  const [displayMode, setDisplayMode] = useState<TranslationDisplayMode>("original");
  const [selectedBoxId, setSelectedBoxId] = useState<string | null>(null);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [isAnalyzing, setIsAnalyzing] = useState(false);
  const autoTranslationKeys = useRef(new Set<string>());

  useEffect(() => {
    let cancelled = false;
    setAnalysisState({ status: "idle" });
    setCorrections([]);
    setTranslations([]);
    setGlossary([]);
    setTranslationSettings(null);
    setTranslationJobState({ status: "unconfigured" });
    setSelectedBoxId(null);
    setDrawerOpen(false);

    Promise.all([
      translationStore.getPageAnalysis(comic.id, state.pageIndex),
      translationStore.listPageCorrections(comic.id, state.pageIndex),
      translationStore.listPageTranslations(comic.id, state.pageIndex),
      libraryStore.listGlossary(comic.id),
      apiStore.getSettings(),
    ])
      .then(([nextAnalysis, nextCorrections, nextTranslations, nextGlossary, nextSettings]) => {
        if (cancelled) return;
        setAnalysisState(nextAnalysis);
        setCorrections(nextCorrections);
        setTranslations(nextTranslations);
        setGlossary(nextGlossary);
        setTranslationSettings(nextSettings);
        setTranslationJobState(stateForTranslations(nextAnalysis, nextTranslations, nextSettings));
      })
      .catch((err) => {
        if (!cancelled) setAnalysisState({ status: "failed", message: errorMessage(err) });
      });

    return () => {
      cancelled = true;
    };
  }, [comic.id, state.pageIndex]);

  const showControls = useCallback(() => {
    setControlsVisible(true);
    if (chromeTimer.current !== null) {
      clearTimeout(chromeTimer.current);
    }
    if (!railOpen) {
      chromeTimer.current = setTimeout(() => {
        setControlsVisible(false);
      }, CHROME_HIDE_DELAY_MS);
    }
  }, [railOpen]);

  const handlePageChange = useCallback(
    (pageIndex: number, scrollRatio: number) => {
      dispatch({ type: "goToPage", pageIndex });
      if (saveTimer.current !== null) {
        clearTimeout(saveTimer.current);
      }
      if (chromeTimer.current !== null) {
        clearTimeout(chromeTimer.current);
      }
      saveTimer.current = setTimeout(() => {
        void libraryStore.saveProgress({ comicId: comic.id, pageIndex, scrollRatio });
      }, SAVE_DEBOUNCE_MS);
    },
    [comic.id],
  );

  useEffect(() => {
    showControls();
  }, [showControls]);

  // 卸载时清掉未完成的防抖保存
  useEffect(
    () => () => {
      if (saveTimer.current !== null) {
        clearTimeout(saveTimer.current);
      }
    },
    [],
  );

  // 键盘翻页：只在翻页模式生效
  useEffect(() => {
    function onKeyDown(e: KeyboardEvent) {
      showControls();
      if (state.mode !== "paged") return;
      if (e.key === "ArrowLeft") {
        dispatch({ type: "goToPage", pageIndex: state.pageIndex - 1 });
      } else if (e.key === "ArrowRight") {
        dispatch({ type: "goToPage", pageIndex: state.pageIndex + 1 });
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [showControls, state.mode, state.pageIndex]);

  // 翻页模式下翻页也保存进度
  useEffect(() => {
    if (state.mode !== "paged") return;
    handlePageChange(state.pageIndex, 0);
  }, [state.mode, state.pageIndex, handlePageChange]);

  // Ctrl+滚轮连续缩放（原生监听：React 的 wheel 是 passive 的，无法 preventDefault）
  const rootRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = rootRef.current;
    if (el === null) return;
    function onWheel(e: WheelEvent) {
      if (!e.ctrlKey) return;
      e.preventDefault();
      // 连续调节：一格滚轮约 10%，丝滑无档位
      const next = state.zoom - Math.round(e.deltaY * 0.1);
      dispatch({ type: "setZoom", zoom: next });
    }
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [state.zoom]);

  // 全屏状态同步（用户按 Esc 退出也要更新）
  useEffect(() => {
    function onFullscreenChange() {
      dispatch({
        type: "setFullscreen",
        isFullscreen: document.fullscreenElement !== null,
      });
    }
    document.addEventListener("fullscreenchange", onFullscreenChange);
    return () =>
      document.removeEventListener("fullscreenchange", onFullscreenChange);
  }, []);

  async function toggleFullscreen() {
    if (document.fullscreenElement !== null) {
      await document.exitFullscreen();
    } else {
      await document.documentElement.requestFullscreen();
    }
  }

  function goToPage(pageIndex: number) {
    dispatch({ type: "goToPage", pageIndex });
    if (state.mode === "continuous") {
      setScrollToPage(pageIndex);
    }
    handlePageChange(pageIndex, 0);
  }

  const analyzeCurrentPage = useCallback(async () => {
    setIsAnalyzing(true);
    try {
      const next = await translationStore.analyzePage(comic.id, state.pageIndex, sourceLanguage);
      setAnalysisState(next);
      if (next.status === "ready") {
        const [nextCorrections, nextTranslations, nextSettings] = await Promise.all([
          translationStore.listPageCorrections(comic.id, state.pageIndex),
          translationStore.listPageTranslations(comic.id, state.pageIndex),
          apiStore.getSettings(),
        ]);
        setCorrections(nextCorrections);
        setTranslations(nextTranslations);
        setTranslationSettings(nextSettings);
        setTranslationJobState(stateForTranslations(next, nextTranslations, nextSettings));
      }
    } catch (err) {
      setAnalysisState({ status: "failed", message: errorMessage(err) });
    } finally {
      setIsAnalyzing(false);
    }
  }, [comic.id, sourceLanguage, state.pageIndex]);

  // 自动识别：自动翻译开启且有 Key 时，翻到未识别页防抖后自动 OCR。
  // 指纹防重复；快速连翻只识别最终停留页；失败/缺模型不自动重试。
  const autoAnalysisKeys = useRef(new Set<string>());
  useEffect(() => {
    if (translationSettings?.autoTranslate !== true || translationSettings.hasKey !== true) return;
    if (analysisState.status !== "idle") return;
    const key = `${comic.id}:${state.pageIndex}`;
    if (autoAnalysisKeys.current.has(key)) return;
    const timer = setTimeout(() => {
      autoAnalysisKeys.current.add(key);
      void analyzeCurrentPage();
    }, AUTO_ANALYZE_DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [analysisState.status, analyzeCurrentPage, comic.id, state.pageIndex, translationSettings]);

  const analysis = analysisState.status === "ready" ? analysisState.analysis : undefined;
  const translateCurrentPage = useCallback(async () => {
    if (translationSettings?.hasKey !== true) {
      setTranslationJobState({ status: "unconfigured" });
      return;
    }
    if (analysisState.status !== "ready") return;
    setTranslationJobState({ status: "translating" });
    try {
      const result = await translationStore.translatePage({
        comicId: comic.id,
        pageIndex: state.pageIndex,
        sourceLanguage,
        targetLanguage: "zh-Hans",
      });
      const nextTranslations = await translationStore.listPageTranslations(comic.id, state.pageIndex);
      setTranslations(nextTranslations);
      setTranslationJobState({ status: "complete", result });
    } catch (err) {
      setTranslationJobState({ status: "failed", message: errorMessage(err) });
    }
  }, [analysisState.status, comic.id, sourceLanguage, state.pageIndex, translationSettings?.hasKey]);

  useEffect(() => {
    if (analysis === undefined || translationSettings?.autoTranslate !== true || translationSettings.hasKey !== true) return;
    if (hasCurrentMachineTranslations(analysisState, translations)) return;
    const key = `${comic.id}:${state.pageIndex}:${analysis.boxes.map((box) => `${box.id}:${box.text}`).join("|")}`;
    if (autoTranslationKeys.current.has(key)) return;
    autoTranslationKeys.current.add(key);
    void translateCurrentPage();
  }, [analysis, analysisState, comic.id, state.pageIndex, translateCurrentPage, translationSettings, translations]);

  const selectedBox = analysis?.boxes.find((box) => box.id === selectedBoxId) ?? null;
  const selectedCorrection = selectedBox === null
    ? undefined
    : corrections.find((correction) => correction.boxId === selectedBox.id);
  const hasBilingual = analysis !== undefined && analysis.boxes.length > 0;
  const hasTranslated = corrections.some((correction) => correction.target.trim().length > 0)
    || hasCurrentMachineTranslations(analysisState, translations);

  function selectBox(boxId: string) {
    setSelectedBoxId(boxId);
    setDrawerOpen(true);
    showControls();
  }

  async function saveCorrection(input: { source: string; target: string }) {
    if (selectedBox === null) return;
    await translationStore.upsertPageCorrection({
      comicId: comic.id,
      pageIndex: state.pageIndex,
      boxId: selectedBox.id,
      ...input,
    });
    const next: PageCorrection = {
      comicId: comic.id,
      pageIndex: state.pageIndex,
      boxId: selectedBox.id,
      source: input.source,
      target: input.target,
      updatedAt: "",
    };
    setCorrections((previous) => [
      ...previous.filter((correction) => correction.boxId !== selectedBox.id),
      next,
    ]);
  }

  async function addGlossary(input: { source: string; target: string }) {
    await libraryStore.upsertGlossaryEntry({ comicId: comic.id, ...input });
    setGlossary(await libraryStore.listGlossary(comic.id));
  }

  return (
    <div className="reader-page" ref={rootRef} onPointerMove={showControls} onFocusCapture={showControls}>
      <ReaderChrome
        comic={comic}
        pages={pages}
        pageIndex={state.pageIndex}
        pageCount={state.pageCount}
        zoom={state.zoom}
        mode={state.mode}
        isFullscreen={state.isFullscreen}
        controlsVisible={controlsVisible}
        railOpen={railOpen}
        onBack={onBack}
        onGoToPage={goToPage}
        onZoomChange={(zoom) => dispatch({ type: "setZoom", zoom })}
        onModeChange={(mode) => dispatch({ type: "setMode", mode })}
        onToggleFullscreen={toggleFullscreen}
        onRailOpenChange={setRailOpen}
        onInteract={showControls}
        translationDisplayMode={displayMode}
        translationState={analysisState}
        translationLanguage={sourceLanguage}
        translationIsAnalyzing={isAnalyzing}
        translationJobState={translationJobState}
        hasBilingual={hasBilingual}
        hasTranslated={hasTranslated}
        onTranslationDisplayModeChange={setDisplayMode}
        onTranslationLanguageChange={setSourceLanguage}
        onAnalyzePage={() => void analyzeCurrentPage()}
        onTranslatePage={() => void translateCurrentPage()}
        onDownloadModel={(model) => {
          const packageId = modelPackageForRequirement(model);
          if (packageId !== null) onOpenModelTasks?.(packageId);
        }}
      />
      <PageStrip
        pages={pages}
        mode={state.mode}
        pageIndex={state.pageIndex}
        zoom={state.zoom}
        scrollToPage={scrollToPage}
        onPageChange={handlePageChange}
        createObserver={createObserver}
        renderOverlay={(index) => (
          index === state.pageIndex ? (
            <TranslationLayer
              analysis={analysis}
              displayMode={displayMode}
              corrections={corrections}
              translations={translations}
              selectedBoxId={selectedBoxId}
              onSelect={selectBox}
            />
          ) : null
        )}
      />
      <CorrectionDrawer
        open={drawerOpen}
        box={selectedBox}
        correction={selectedCorrection}
        glossary={glossary}
        onClose={() => setDrawerOpen(false)}
        onSave={saveCorrection}
        onAddGlossary={addGlossary}
      />
    </div>
  );
}

export function modelPackageForRequirement(model: string): string | null {
  return ({
    "detector.onnx": "comic-detector",
    "manga-ocr": "japanese-ocr",
    "korean-rec": "korean-ocr",
    "english-rec": "english-ocr",
  } as Record<string, string>)[model] ?? null;
}
