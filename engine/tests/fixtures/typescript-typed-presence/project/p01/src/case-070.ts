import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export const arrow = (q?: string) => (q ? q.trim() : "");
arrow("");
export const other = (q?: string) => (q ? q.trim() : "");
other("a");
export function third(q?: string, r?: string) { return [q ? q.trim() : 1, r ? r.trim() : 2]; }
third("a", ``);
third(...[""]);
