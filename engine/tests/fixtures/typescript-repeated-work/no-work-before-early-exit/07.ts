import { readFile, readFileSync } from "node:fs";
import fs from "node:fs/promises";
export function f(paths: string[], skip: Set<string>) { for (const path of paths) { const text = readFileSync(path, "utf8").split("\n").filter((line) => line.length > 0); if (path === "") continue; console.log(text); } }