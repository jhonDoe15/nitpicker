import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(s: Shape, name: string | undefined, on: boolean) { return [s.name || "x", s.name || "", s.flag || false, s.flag || on, s.flag || s.name, name || "x", s.name || s.code || "y", (s.name || s.code) ? 1 : 2, !(s.name || s.code), s.kind || "z"]; }
f({}, "", false);
