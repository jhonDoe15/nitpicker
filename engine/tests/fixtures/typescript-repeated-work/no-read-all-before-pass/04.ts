import { readFile } from "node:fs/promises";
import fs from "node:fs";
export async function f() { const documents = await Promise.all(["a.json", "b.json"].map((path) => readFile(path, "utf8"))); for (const document of documents) summarize(document); }
declare function summarize(text: string): void;