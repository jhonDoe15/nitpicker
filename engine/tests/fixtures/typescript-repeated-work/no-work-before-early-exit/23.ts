import { readFile, readFileSync } from "node:fs";
import fs from "node:fs/promises";
export function f(path: string, enabled: boolean) { const text = readFileSync(path, "utf8"); if (!enabled) return ""; }