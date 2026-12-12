import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(o: Record<string, string | undefined>, key: string, other: string) { return [o[key] ? o[key]!.trim() : 1, o[other] ? o[other] : 2, o["lit"] ? o["lit"] : 3]; }
f({}, "", "x");
