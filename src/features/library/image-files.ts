export const IMAGE_EXTENSIONS = new Set([
  "avif",
  "bmp",
  "gif",
  "jpeg",
  "jpg",
  "png",
  "webp",
]);

/** 自然序比较：数字段按数值比较（page-2 < page-10），其余按字典序。 */
export function naturalCompare(a: string, b: string): number {
  const chunksOf = (s: string) => s.split(/(\d+)/).filter(Boolean);
  const ac = chunksOf(a);
  const bc = chunksOf(b);
  for (let i = 0; i < Math.max(ac.length, bc.length); i += 1) {
    const x = ac[i];
    const y = bc[i];
    if (x === undefined) return -1;
    if (y === undefined) return 1;
    const xn = /^\d+$/.test(x) ? Number(x) : Number.NaN;
    const yn = /^\d+$/.test(y) ? Number(y) : Number.NaN;
    if (!Number.isNaN(xn) && !Number.isNaN(yn)) {
      if (xn !== yn) return xn - yn;
      if (x.length !== y.length) return x.length - y.length; // 前导零：001 < 01
    } else if (x !== y) {
      return x < y ? -1 : 1;
    }
  }
  return 0;
}

export function naturalPageSort(paths: string[]): string[] {
  return [...paths].sort(naturalCompare);
}
