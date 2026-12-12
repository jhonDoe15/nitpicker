import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
export const text = readFileSync("a.txt", "utf8"); export const lines = text.split(EOL);