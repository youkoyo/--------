import { useEffect, useRef, useState, type ReactNode } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";

import type { ReadingMode } from "./reader-reducer";

export interface PageStripProps {
  pages: string[];
  mode: ReadingMode;
  pageIndex: number;
  zoom: number;
  /** 外部请求滚动到的页码（连续模式）；处理后由父组件清回 null */
  scrollToPage: number | null;
  onPageChange: (pageIndex: number, scrollRatio: number) => void;
  renderOverlay?: (pageIndex: number) => ReactNode;
  /** 可注入的观察器工厂（测试用）；缺省用 IntersectionObserver，rootMargin 200% 预载前后两屏 */
  createObserver?: (
    cb: (
      entries: Array<Pick<IntersectionObserverEntry, "target" | "isIntersecting">>,
      observer: unknown,
    ) => void,
  ) => IntersectionObserver;
}

interface PageImageProps {
  index: number;
  src: string;
  mode: ReadingMode;
  zoom: number;
  failed: boolean;
  onError: (index: number) => void;
  onRetry: (index: number) => void;
}

function PageImage({ index, src, mode, zoom, failed, onError, onRetry }: PageImageProps) {
  if (failed) {
    return (
      <div className="page-error" role="alert">
        <p>第 {index + 1} 页加载失败</p>
        <button type="button" onClick={() => onRetry(index)}>
          重试
        </button>
      </div>
    );
  }
  // zoom 100 = 适配：宽高都不超出可视区（大图/跨页/banner 都完整可见）。
  // 翻页模式的可视区高度固定，但 .page-media 高度由内容决定，img 的百分比
  // max-height 解析不出来，所以改用容器查询单位直接相对 .page-strip 约束；
  // 连续模式垂直滚动，只需相对父容器限宽。
  // 其他档位相对容器宽度缩放，允许溢出滚动。
  const style =
    zoom === 100
      ? mode === "paged"
        ? { maxWidth: "100cqw", maxHeight: "100cqh" }
        : { maxWidth: "100%", maxHeight: "100%" }
      : { width: `${zoom}%`, maxWidth: "none", maxHeight: "none" };
  return (
    <img
      src={convertFileSrc(src)}
      alt={`第 ${index + 1} 页`}
      style={style}
      onError={() => onError(index)}
    />
  );
}

export function PageStrip({
  pages,
  mode,
  pageIndex,
  zoom,
  scrollToPage,
  onPageChange,
  renderOverlay,
  createObserver,
}: PageStripProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState<ReadonlySet<number>>(new Set());
  const [failed, setFailed] = useState<ReadonlySet<number>>(new Set());

  // 连续模式：观察所有页容器，进入视口（含 200% 缓冲，约前后两页）才渲染 img
  useEffect(() => {
    if (mode !== "continuous") return;
    const container = containerRef.current;
    if (container === null) return;
    const factory =
      createObserver ??
      ((cb: (entries: IntersectionObserverEntry[], observer: IntersectionObserver) => void) =>
        new IntersectionObserver(cb, { root: container, rootMargin: "200% 0px" }));
    const observer = factory((entries) => {
      setVisible((prev) => {
        const next = new Set(prev);
        for (const entry of entries) {
          const idx = Number((entry.target as HTMLElement).dataset.pageIndex);
          if (entry.isIntersecting) {
            next.add(idx);
          } else {
            next.delete(idx);
          }
        }
        return next;
      });
    });
    container
      .querySelectorAll("[data-page-index]")
      .forEach((el) => observer.observe(el));
    return () => observer.disconnect();
  }, [mode, pages, createObserver]);

  // 跳转：连续模式滚动到目标页容器
  useEffect(() => {
    if (scrollToPage === null || mode !== "continuous") return;
    containerRef.current
      ?.querySelector(`[data-page-index="${scrollToPage}"]`)
      // jsdom 等环境无 scrollIntoView，缺失时静默跳过（仅测试环境）
      ?.scrollIntoView?.();
  }, [scrollToPage, mode]);

  function handleScroll() {
    const el = containerRef.current;
    if (el === null) return;
    const scrollable = el.scrollHeight - el.clientHeight;
    const scrollRatio = scrollable > 0 ? el.scrollTop / scrollable : 0;
    const current = visible.size > 0 ? Math.min(...visible) : pageIndex;
    onPageChange(current, scrollRatio);
  }

  function handleError(index: number) {
    setFailed((prev) => new Set(prev).add(index));
  }

  function handleRetry(index: number) {
    // failed 复位后 React 重挂该页 img，自动重新加载，无需额外 key
    setFailed((prev) => {
      const next = new Set(prev);
      next.delete(index);
      return next;
    });
  }

  if (mode === "paged") {
    return (
      <div className="page-strip paged">
        <div className="page-media">
          <PageImage
            index={pageIndex}
            src={pages[pageIndex]}
            mode={mode}
            zoom={zoom}
            failed={failed.has(pageIndex)}
            onError={handleError}
            onRetry={handleRetry}
          />
          {renderOverlay?.(pageIndex)}
        </div>
      </div>
    );
  }

  return (
    <div
      className="page-strip continuous"
      ref={containerRef}
      onScroll={handleScroll}
    >
      {pages.map((src, i) => (
        <div key={src} data-page-index={i} className="page-slot">
          {visible.has(i) ? (
            <div className="page-media">
              <PageImage
                index={i}
                src={src}
                mode={mode}
                zoom={zoom}
                failed={failed.has(i)}
                onError={handleError}
                onRetry={handleRetry}
              />
              {renderOverlay?.(i)}
            </div>
          ) : (
            <div className="page-placeholder">第 {i + 1} 页</div>
          )}
        </div>
      ))}
    </div>
  );
}
