import picomatch from "picomatch";
export function f(xs: string[], p: string) { for (const x of xs) { const m = picomatch(p); return m(x); } return false; }