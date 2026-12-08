export function f(a: number[]) { const kept = a.filter(Boolean); const labels = kept.map(String);
  return kept.map((x, i) => use(x, labels[i])); }
declare function use(...xs: unknown[]): void;