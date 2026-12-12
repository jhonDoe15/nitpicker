export function f(a: number[], b: number[]) { const pairs = a.map((x, i) => [x, b[i]!] as const);
  return pairs.filter(([x]) => x > 0); }