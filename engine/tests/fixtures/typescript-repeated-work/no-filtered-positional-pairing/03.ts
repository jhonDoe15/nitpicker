export function f(a: number[], out: number[]) { const kept = a.filter(Boolean); for (let i = 0; i < kept.length;
  i++) out[i] = kept[i]! * 2; }