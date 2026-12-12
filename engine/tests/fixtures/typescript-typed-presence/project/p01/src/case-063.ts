import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(s: Shape, t: Shape) { return [s.name && s.name.length, s.name && t.name, s.code && s.flag && use(s.code), s.name && (() => s.name), (s.name && s.code) && s.name, s.name ?? s.code, s.flag && !s.flag]; }
