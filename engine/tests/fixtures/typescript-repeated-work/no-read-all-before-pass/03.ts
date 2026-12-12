import { readFile } from "node:fs/promises";
import fs from "node:fs";
export async function f(paths: string[]) { for (const path of paths) { summarize(await readFile(path, "utf8")); } }
declare function summarize(text: string): void;