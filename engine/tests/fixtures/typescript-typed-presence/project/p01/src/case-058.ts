import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(a: true | undefined, b: false | undefined, c: boolean | undefined, d: "a" | undefined, e: string | number | undefined, g: any, h: unknown, i: null | undefined, j: "" | undefined, k: false | "a" | undefined) { return [a ? [a] : 1, b ? [b] : 2, c ? [c] : 3, d ? [d] : 4, e ? [e] : 5, g ? [g] : 6, h ? [h] : 7, i ? [i] : 8, j ? [j] : 9, k ? [k] : 10]; }
f(true, false, false, "a", "", "", "", null, "", false);
