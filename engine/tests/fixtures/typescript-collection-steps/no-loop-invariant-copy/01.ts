export function f(xs: Row[], buf: number[], history: number[][]) { for (const x of xs) { fill(buf, x);
  history.push([...buf]); } }
declare function fill(b: number[], x: Row): void;