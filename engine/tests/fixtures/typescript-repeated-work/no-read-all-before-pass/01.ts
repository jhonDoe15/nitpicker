import { readFile } from "node:fs/promises";
import fs from "node:fs";
export async function f(paths: string[]) { const documents = await Promise.all(paths.map((path) => readFile(path, "utf8"))); for (const document of documents) { await fs.promises.writeFile("out", document); } }