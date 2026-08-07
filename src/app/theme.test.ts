import { describe, expect, it } from "vitest";
import { resolveTheme } from "./theme";

describe("resolveTheme", () => {
  it.each([
    { systemDark: false },
    { systemDark: true },
  ])("偏好 paper 时恒返回 paper（systemDark=$systemDark）", ({ systemDark }) => {
    expect(resolveTheme("paper", systemDark)).toBe("paper");
  });

  it.each([
    { systemDark: false },
    { systemDark: true },
  ])("偏好 night 时恒返回 night（systemDark=$systemDark）", ({ systemDark }) => {
    expect(resolveTheme("night", systemDark)).toBe("night");
  });

  it("偏好 system 且系统为浅色时返回 paper", () => {
    expect(resolveTheme("system", false)).toBe("paper");
  });

  it("偏好 system 且系统为深色时返回 night", () => {
    expect(resolveTheme("system", true)).toBe("night");
  });
});
