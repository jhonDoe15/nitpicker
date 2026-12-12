import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(s: Shape) { if (s.name || s.code) { use(1); } while (s.name || s.code) { use(2); } for (; s.name || s.code;) { use(3); } do { use(4); } while (!(s.name || !s.code)); const v = s.name || s.code; return v; }
