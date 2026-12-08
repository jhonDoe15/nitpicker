import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
export function f(path: string) { const text = path; return text.split("\n"); }