import { describe, expect, it } from "vitest";

import { IMAGE_EXTENSIONS, naturalPageSort } from "./image-files";

describe("IMAGE_EXTENSIONS", () => {
  it("包含常见漫画图片格式", () => {
    for (const ext of ["avif", "bmp", "gif", "jpeg", "jpg", "png", "webp"]) {
      expect(IMAGE_EXTENSIONS.has(ext)).toBe(true);
    }
  });
});

describe("naturalPageSort", () => {
  it("page-2.jpg 排在 page-10.jpg 前", () => {
    const sorted = naturalPageSort(["page-10.jpg", "page-2.jpg", "page-1.jpg"]);
    expect(sorted).toEqual(["page-1.jpg", "page-2.jpg", "page-10.jpg"]);
  });

  it("按文件名排序而不是完整路径", () => {
    const sorted = naturalPageSort([
      "D:/manga/ch2/page-1.jpg",
      "D:/manga/ch10/page-2.jpg",
      "D:/manga/ch2/page-2.jpg",
    ]);
    expect(sorted).toEqual([
      "D:/manga/ch2/page-1.jpg",
      "D:/manga/ch2/page-2.jpg",
      "D:/manga/ch10/page-2.jpg",
    ]);
  });

  it("数字相同则按其余部分字典序", () => {
    const sorted = naturalPageSort(["page-1b.jpg", "page-1a.jpg"]);
    expect(sorted).toEqual(["page-1a.jpg", "page-1b.jpg"]);
  });

  it("不修改原数组", () => {
    const input = ["page-2.jpg", "page-1.jpg"];
    naturalPageSort(input);
    expect(input).toEqual(["page-2.jpg", "page-1.jpg"]);
  });
});
