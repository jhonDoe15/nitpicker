import { readFile } from "node:fs/promises";
import fs from "node:fs";
export async function f(paths: string[]) { const documents = await Promise.all(paths.map((path) => readFile(path, "utf8"))); documents.forEach((document, index) => { writeBack(paths[index]!, document); }); }
declare function writeBack(path: string, text: string): void;