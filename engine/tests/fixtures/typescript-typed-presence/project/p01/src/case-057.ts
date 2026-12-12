import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f<T, U extends string, V extends unknown, W extends {}>(t: T, u: U | undefined, v: V | null, w: W, x: T | undefined, y: T[]) { return [t ? [t] : 1, u ? [u] : 2, v ? [v] : 3, w ? [w] : 4, x ? [x] : 5, y ? [y] : 6]; }
