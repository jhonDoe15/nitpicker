import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
export const parts = readFileSync("a.txt", "utf8").split(",");