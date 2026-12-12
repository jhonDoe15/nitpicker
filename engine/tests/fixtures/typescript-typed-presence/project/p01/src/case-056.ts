import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(level: Level | undefined, text: `a${string}` | undefined, brand: (string & { b?: 1 }) | undefined) { return [level ? level : 1, text ? text : 2, brand ? brand : 3]; }
export function g(level?: Level) { if (level) { use(level); } }
