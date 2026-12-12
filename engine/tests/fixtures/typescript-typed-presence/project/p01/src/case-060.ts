import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(s: Shape, list: Shape[]) { if (!s.name) { return 0; } use(s.name); for (const each of list) { if (!each.code) { continue; } use(each.code); } while (list.length > 0) { if (!s.flag) break; use(s.flag); } if (!s.quoted) throw new Error("x"); return s.quoted; }
