import picomatch from "picomatch";
export function f(xs: string[], o: { g: string }) { for (const x of xs) { rot(o); picomatch(o.g)(x); } }
declare function rot(o: { g: string }): void;