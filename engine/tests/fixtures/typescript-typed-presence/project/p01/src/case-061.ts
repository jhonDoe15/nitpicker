import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(s: Shape, n: number) { if (!s.name) { use(1); return 0; } switch (n) { case 1: if (!s.code) { return 1; } use(s.code); } if (!s.code) { return 2; } else { use(s.code); } if (!s.tpl) return 3; return 4; }
