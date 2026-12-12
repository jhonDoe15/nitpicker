import picomatch from "picomatch";
let g = "a"; function bump() { g += "x"; }
export function f(xs: string[]) { for (const x of xs) { bump(); picomatch(g)(x); } }