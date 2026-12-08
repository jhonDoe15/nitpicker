export function f(a: number[], b: number[]) { const ka = a.filter((x) => x > 0); const kb = b.filter((x) => x > 0);
  return ka.map((x, i) => x + kb[i]!); }