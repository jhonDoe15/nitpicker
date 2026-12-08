import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
const text = readFileSync("a.txt", "utf8"); export const lines = text.split("\n");