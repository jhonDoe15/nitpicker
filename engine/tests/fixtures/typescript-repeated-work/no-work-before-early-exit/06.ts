import { readFile, readFileSync } from "node:fs";
import fs from "node:fs/promises";
export async function f(path: string, enabled: boolean) { const text = await fs.readFile(path, "utf8"); if (!enabled) { return ""; } return text; }