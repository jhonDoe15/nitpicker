import picomatch from "picomatch";
export function f(xs: string[], p: string, cache: Map<string, unknown>) { for (const x of xs) { if (!cache.has(p)) cache.set(p, picomatch(p)); console.log(x); } }