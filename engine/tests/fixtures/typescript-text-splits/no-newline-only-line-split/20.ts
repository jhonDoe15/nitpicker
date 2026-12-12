import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
export async function load(p: string) { const text = await readFile(p, "utf8"); return text.split('\n'); }