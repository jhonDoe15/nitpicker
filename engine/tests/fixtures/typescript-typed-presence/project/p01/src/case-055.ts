import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(h: Holder) { return [h.own ? h.own : 1, h.kept ? h.kept : 2, h.title ? h.title : 3, h.count ? h.count : 4]; }
