import { statSync } from "node:fs";
export function f(p: string) { if (statSync(p)) return statSync(p).size; return 0; }