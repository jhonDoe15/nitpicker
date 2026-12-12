import { readFile } from "node:fs/promises";
import fs from "node:fs";
export async function f(paths: string[]) { const documents = await Promise.all(paths.map((path) => load(path))); for (const document of documents) summarize(document); }
declare function summarize(text: string): void;
declare function load(path: string): Promise<string>;