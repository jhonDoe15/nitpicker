import { readFile } from "node:fs/promises";
import fs from "node:fs";
export function f(paths: string[]) { const configs = paths.map((path) => JSON.parse(fs.readFileSync(path, "utf8")) as { name: string }); configs.forEach((config) => console.log(config.name)); }