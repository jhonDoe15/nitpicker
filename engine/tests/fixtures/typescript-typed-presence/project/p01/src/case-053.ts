import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(s: Shape) { return [s.name ? s.name.trim() : 1, s.flag ? s.flag : 2, s.code ? s.code : 3, s.kind ? s.kind : 4, s.hex ? s.hex : 5, s.dec ? s.dec : 6, s.exp ? s.exp : 7, s.neg ? s.neg : 8, s.big ? s.big : 9, s.tpl ? s.tpl : 10]; }
