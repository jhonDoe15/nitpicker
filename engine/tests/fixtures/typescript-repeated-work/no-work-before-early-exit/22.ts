import { readFile, readFileSync } from "node:fs";
import fs from "node:fs/promises";
export async function f(path: string, job: { cancelled: boolean }) { const text = await fs.readFile(path, "utf8"); if (job.cancelled) return ""; return text; }