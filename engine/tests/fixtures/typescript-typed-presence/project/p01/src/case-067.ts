import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f<T>(a: T[], b: ("" | "a" | undefined)[], c: { v?: "" | "a" }[]) { return [a.filter((v) => !!v), a.filter((v) => !v), a.filter(function (v) { return v; }), a.filter((v, i) => v), a.filter((v: T) => v), b.filter((v) => (v)), b.filter(({ length }: any) => length), c.filter(({ v }) => v), c.filter((x) => x.v), b.filter((v) => { use(v); return v; }), b.filter(async (v) => v), b.filter((...v) => v)]; }
