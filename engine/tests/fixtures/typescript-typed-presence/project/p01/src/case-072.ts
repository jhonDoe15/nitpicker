import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(s: Shape | undefined, t: { deep?: { name?: string } }) { return [s?.name ? s.name : 1, s?.name ? s?.name : 2, t.deep?.name ? t.deep.name : 3, t.deep!.name ? t.deep!.name : 4]; }
export const seed = { deep: { name: "" } } satisfies { deep?: { name?: string } };
