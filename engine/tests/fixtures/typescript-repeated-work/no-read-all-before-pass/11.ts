import { readFile } from "node:fs/promises";
import fs from "node:fs";
export function f(paths: string[]) { const texts: string[] = []; for (const path of paths) { texts.push(fs.readFileSync(path, "utf8")); } texts.sort(); for (const text of texts) summarize(text); }
declare function summarize(text: string): void;