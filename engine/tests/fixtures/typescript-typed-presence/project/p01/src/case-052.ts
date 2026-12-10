import type { Options } from "./options";
export function f(o: Options, out: boolean[]) { if (o.quiet) { out.push(o.quiet); } }
