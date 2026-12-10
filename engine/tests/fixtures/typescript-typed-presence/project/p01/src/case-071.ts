import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
// héllo 😀
export function f(s: Shape) { const 名 = s.name; return ["😀", s.name ? s.name.trim() : "😀", 名 ? 名 : 1, s.viaClass ? s.viaClass : 2]; }
export class K implements Shape { viaClass?: string; set() { this.viaClass = ""; } }
