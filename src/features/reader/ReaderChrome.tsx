import { convertFileSrc } from "@tauri-apps/api/core";
import { ArrowLeft, Maximize2, Minimize2, Minus, PanelLeft, Plus } from "lucide-react";

import { ThemeSwitch } from "../../app/ThemeSwitch";
import { IconButton } from "../../components/ui/IconButton";
import { SegmentedControl } from "../../components/ui/SegmentedControl";
import type { Comic, PageAnalysisState, ReaderTranslationState, SourceLanguage } from "../../lib/domain";
import { TranslationHud } from "../translation/TranslationHud";
import type { TranslationDisplayMode } from "../translation/TranslationLayer";
import { ZOOM_MAX, ZOOM_MIN, type ReadingMode } from "./reader-reducer";

export interface ReaderChromeProps {
  comic: Comic;
  pages: readonly string[];
  pageIndex: number;
  pageCount: number;
  mode: ReadingMode;
  zoom: number;
  isFullscreen: boolean;
  controlsVisible: boolean;
  railOpen: boolean;
  onBack: () => void;
  onGoToPage: (pageIndex: number) => void;
  onModeChange: (mode: ReadingMode) => void;
  onZoomChange: (zoom: number) => void;
  onToggleFullscreen: () => void;
  onRailOpenChange: (open: boolean) => void;
  onInteract: () => void;
  translationDisplayMode?: TranslationDisplayMode;
  translationState?: PageAnalysisState;
  translationLanguage?: SourceLanguage;
  translationIsAnalyzing?: boolean;
  translationJobState?: ReaderTranslationState;
  hasBilingual?: boolean;
  hasTranslated?: boolean;
  onTranslationDisplayModeChange?: (mode: TranslationDisplayMode) => void;
  onTranslationLanguageChange?: (language: SourceLanguage) => void;
  onAnalyzePage?: () => void;
  onTranslatePage?: () => void;
  onDownloadModel?: (model: string) => void;
}

const MODE_OPTIONS = [
  { value: "paged", label: "翻页模式" },
  { value: "continuous", label: "连续模式" },
] as const;

export function ReaderChrome({
  comic,
  pages,
  pageIndex,
  pageCount,
  mode,
  zoom,
  isFullscreen,
  controlsVisible,
  railOpen,
  onBack,
  onGoToPage,
  onModeChange,
  onZoomChange,
  onToggleFullscreen,
  onRailOpenChange,
  onInteract,
  translationDisplayMode = "original",
  translationState = { status: "idle" },
  translationLanguage = "ja",
  translationIsAnalyzing = false,
  translationJobState = { status: "unconfigured" },
  hasBilingual = false,
  hasTranslated = false,
  onTranslationDisplayModeChange = () => {},
  onTranslationLanguageChange = () => {},
  onAnalyzePage = () => {},
  onTranslatePage = () => {},
  onDownloadModel,
}: ReaderChromeProps) {
  const chromeClassName = controlsVisible ? "reader-chrome" : "reader-chrome is-hidden";

  return (
    <>
      <header className={chromeClassName} onPointerMove={onInteract}>
        <IconButton label="返回书库" icon={ArrowLeft} onClick={onBack} />
        <span className="reader-chrome-title">{comic.title}</span>
        <IconButton
          label={railOpen ? "关闭页面缩略图" : "打开页面缩略图"}
          icon={PanelLeft}
          pressed={railOpen}
          onClick={() => onRailOpenChange(!railOpen)}
        />
        <SegmentedControl
          label="阅读模式"
          value={mode}
          options={MODE_OPTIONS}
          onChange={onModeChange}
        />
        <SegmentedControl
          label="翻译显示"
          value={translationDisplayMode}
          options={[
            { value: "original", label: "原图" },
            { value: "bilingual", label: "双语", disabled: !hasBilingual },
            { value: "translated", label: "译文", disabled: !hasTranslated },
          ] as const}
          onChange={onTranslationDisplayModeChange}
        />
        <details className="reader-toc">
          <summary role="button" aria-label="目录">目录</summary>
          <nav aria-label="目录">
            {pages.map((page, index) => (
              <button
                key={page}
                type="button"
                aria-current={index === pageIndex ? "page" : undefined}
                onClick={() => onGoToPage(index)}
              >
                第 {index + 1} 页
              </button>
            ))}
          </nav>
        </details>
        <div className="reader-zoom" aria-label="缩放控制">
          <IconButton label="缩小" icon={Minus} disabled={zoom <= ZOOM_MIN} onClick={() => onZoomChange(zoom - 25)} />
          <span>{zoom}%</span>
          <IconButton label="放大" icon={Plus} disabled={zoom >= ZOOM_MAX} onClick={() => onZoomChange(zoom + 25)} />
        </div>
        <IconButton
          label={isFullscreen ? "退出全屏" : "进入全屏"}
          icon={isFullscreen ? Minimize2 : Maximize2}
          onClick={onToggleFullscreen}
        />
        <ThemeSwitch />
        <span className="reader-page-indicator" data-testid="page-indicator">
          第 {pageIndex + 1} / {pageCount} 页
        </span>
        <TranslationHud
          state={translationState}
          language={translationLanguage}
          isAnalyzing={translationIsAnalyzing}
          translationState={translationJobState}
          onLanguageChange={onTranslationLanguageChange}
          onAnalyze={onAnalyzePage}
          onTranslate={onTranslatePage}
          onDownloadModel={onDownloadModel}
        />
      </header>
      <aside
        className={railOpen ? "reader-thumbnail-rail is-open" : "reader-thumbnail-rail"}
        aria-label="页面缩略图"
        data-open={railOpen}
        onPointerMove={onInteract}
      >
        {railOpen && (
          <div className="reader-thumbnail-list">
            {pages.map((page, index) => (
              <button
                key={page}
                type="button"
                aria-label={`第 ${index + 1} 页`}
                aria-current={index === pageIndex ? "page" : undefined}
                onClick={() => onGoToPage(index)}
              >
                <img src={convertFileSrc(page)} alt="" />
                <span>{index + 1}</span>
              </button>
            ))}
          </div>
        )}
      </aside>
      <footer
        className={controlsVisible ? "reader-hud" : "reader-hud is-hidden"}
        aria-label="阅读状态"
        role="contentinfo"
      >
        第 {pageIndex + 1} / {pageCount} 页 · {mode === "paged" ? "翻页模式" : "连续模式"} · {zoom}%
      </footer>
    </>
  );
}
