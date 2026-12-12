export function f(a: number[], b: number[], mode: "reverse") { const ka = a[mode](); const kb = b.sort();
  return ka.map((x, i) => x + kb[i]!); }