export function f(a: number[], b: number[]) { const ka = a.sort(); const kb = b.sort();
  return ka.map((x, i) => x + kb[i]!); }