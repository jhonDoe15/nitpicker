import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export function f(s: Shape) { if (s.name) { use(s.name); } else { use(s.code); } if (s.code) use(s.code); if (s.tpl) { use(s); } if (s!.passed) { use(s.passed); } if (s?.listed) { use(s!.listed); } if ((s.quoted)) { use(s.quoted!); } }
