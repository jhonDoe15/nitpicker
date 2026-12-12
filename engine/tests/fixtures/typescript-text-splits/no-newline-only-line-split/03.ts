import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
export const lines = readFileSync("a.txt", "utf8").replace(/\r\n/g, "\n").split("\n");