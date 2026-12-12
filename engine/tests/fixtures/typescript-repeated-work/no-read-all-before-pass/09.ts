import { readFile } from "node:fs/promises";
import fs from "node:fs";
export async function f(paths: string[], rounds: number[]) { const documents = await Promise.all(paths.map((path) => readFile(path, "utf8"))); for (const round of rounds) { for (const document of documents) summarize(document + String(round)); } }
declare function summarize(text: string): void;