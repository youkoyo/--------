import { describe, expect, it } from "vitest";

import {
  readerReducer,
  ZOOM_MAX,
  ZOOM_MIN,
  type ReaderState,
} from "./reader-reducer";

const baseState: ReaderState = {
  pageIndex: 0,
  pageCount: 12,
  zoom: 100,
  mode: "continuous",
  isFullscreen: false,
};

describe("readerReducer", () => {
  describe("goToPage 页码边界", () => {
    it("负数页码钳到 0", () => {
      const next = readerReducer(baseState, { type: "goToPage", pageIndex: -1 });
      expect(next.pageIndex).toBe(0);
    });

    it("超出页数钳到最后一页", () => {
      const next = readerReducer(baseState, { type: "goToPage", pageIndex: 12 });
      expect(next.pageIndex).toBe(11);
    });

    it("正常页码不变", () => {
      const next = readerReducer(baseState, { type: "goToPage", pageIndex: 5 });
      expect(next.pageIndex).toBe(5);
    });
  });

  describe("setZoom 缩放限制", () => {
    it(`最小 ${ZOOM_MIN}%`, () => {
      const next = readerReducer(baseState, { type: "setZoom", zoom: 10 });
      expect(next.zoom).toBe(ZOOM_MIN);
    });

    it(`最大 ${ZOOM_MAX}%`, () => {
      const next = readerReducer(baseState, { type: "setZoom", zoom: 999 });
      expect(next.zoom).toBe(ZOOM_MAX);
    });

    it("范围内正常设置", () => {
      const next = readerReducer(baseState, { type: "setZoom", zoom: 150 });
      expect(next.zoom).toBe(150);
    });
  });

  describe("setMode", () => {
    it("连续/翻页模式切换后当前页不变", () => {
      const at5 = readerReducer(baseState, { type: "goToPage", pageIndex: 5 });
      const next = readerReducer(at5, { type: "setMode", mode: "paged" });
      expect(next.mode).toBe("paged");
      expect(next.pageIndex).toBe(5);
    });
  });

  describe("setFullscreen", () => {
    it("切换全屏标志", () => {
      const next = readerReducer(baseState, { type: "setFullscreen", isFullscreen: true });
      expect(next.isFullscreen).toBe(true);
    });
  });
});
