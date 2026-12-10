import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(s: Shape) { const { name, code: renamed } = s; const copy = s.name; let later: string | undefined; later = ""; return [name ? name.trim() : 1, renamed ? renamed : 2, copy ? copy : 3, later ? later : 4]; }
