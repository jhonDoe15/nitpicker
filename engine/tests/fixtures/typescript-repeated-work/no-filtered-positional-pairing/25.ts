export function f(b: number[]) { const ka = load(); const kb = b.filter((y) => y > 0); return ka.map((x, i) => x + kb[i]!); }
declare function load(): number[];