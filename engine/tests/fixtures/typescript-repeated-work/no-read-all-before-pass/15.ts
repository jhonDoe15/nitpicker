import { readFile } from "node:fs/promises";
import fs from "node:fs";
export async function f(paths: string[]) { const texts = []; for (const path of paths) texts.push(await readFile(path, "utf8")); for (const text of texts) summarize(text); }
declare function summarize(text: string): void;