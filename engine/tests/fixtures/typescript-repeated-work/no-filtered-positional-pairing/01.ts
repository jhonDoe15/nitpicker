export function f(xs: string[]) { const unique = xs.filter((x) => x.length > 0); const sizes = sizesOf(unique);
  return unique.map((spec, index) => ({ spec, size: sizes[index] })); }
declare function sizesOf(xs: string[]): number[];