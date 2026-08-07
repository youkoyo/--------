import { describe, expect, it } from "vitest";
import { clampProgress } from "./domain";

describe("clampProgress", () => {
  it("页码小于 0 时钳到 0", () => {
    expect(clampProgress(-1, 12)).toBe(0);
  });

  it("页码达到 pageCount 时钳到最后一页", () => {
    expect(clampProgress(12, 12)).toBe(11);
  });

  it("正常页码保持不变", () => {
    expect(clampProgress(5, 12)).toBe(5);
    expect(clampProgress(0, 12)).toBe(0);
    expect(clampProgress(11, 12)).toBe(11);
  });

  it("pageCount 为 0 时返回 0", () => {
    expect(clampProgress(3, 0)).toBe(0);
  });
});
