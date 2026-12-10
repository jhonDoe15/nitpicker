import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(first?: string, second?: boolean) { return [first ? first.trim() : 1, second ? [second] : 2, first ? first : 3]; }
export function g(only?: string) { return only ? only.trim() : 1; }
g.call(null, "");
export function h(only?: string) { return only ? only.trim() : 1; }
h?.("");
new (class { constructor(public p?: string) {} })("");
