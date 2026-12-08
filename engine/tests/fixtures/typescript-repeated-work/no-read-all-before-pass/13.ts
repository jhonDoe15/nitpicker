import { readFile } from "node:fs/promises";
import fs from "node:fs";
export function f(paths: string[]) { const contents: string[] = []; for (const path of paths) { contents.push(fs.readFileSync(path, "utf8")); } for (const content of contents) { summarize(content); } }
declare function summarize(text: string): void;