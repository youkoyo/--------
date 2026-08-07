import { clampProgress } from "../../lib/domain";

export type ReadingMode = "continuous" | "paged";

export interface ReaderState {
  pageIndex: number;
  pageCount: number;
  zoom: number;
  mode: ReadingMode;
  isFullscreen: boolean;
}

export type ReaderAction =
  | { type: "goToPage"; pageIndex: number }
  | { type: "setZoom"; zoom: number }
  | { type: "setMode"; mode: ReadingMode }
  | { type: "setFullscreen"; isFullscreen: boolean };

export const ZOOM_MIN = 10;
export const ZOOM_MAX = 400;

function clampZoom(zoom: number): number {
  return Math.min(Math.max(zoom, ZOOM_MIN), ZOOM_MAX);
}

export function readerReducer(
  state: ReaderState,
  action: ReaderAction,
): ReaderState {
  switch (action.type) {
    case "goToPage":
      return {
        ...state,
        pageIndex: clampProgress(action.pageIndex, state.pageCount),
      };
    case "setZoom":
      return { ...state, zoom: clampZoom(action.zoom) };
    case "setMode":
      return { ...state, mode: action.mode };
    case "setFullscreen":
      return { ...state, isFullscreen: action.isFullscreen };
  }
}
