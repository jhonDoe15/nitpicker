import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(s: Shape) { return [s.quoted ? s.quoted : 1, s.computed ? s.computed : 2, s.nested?.inner ? s.nested.inner : 3, s.listed ? s.listed : 4, s.passed ? s.passed : 5, s.element ? s.element : 6, s.compound ? s.compound : 7, s.untouched ? s.untouched : 8]; }
