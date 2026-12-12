import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
export const lines = readFileSync("a.txt", "utf8").split(/\r\n|\r|\n/);