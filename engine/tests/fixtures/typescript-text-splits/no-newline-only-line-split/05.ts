import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
export const text = readFileSync("a.txt", "utf8").replaceAll("\r\n", "\n"); export const lines = text.split("\n");