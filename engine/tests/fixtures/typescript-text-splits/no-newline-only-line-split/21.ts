import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
export async function load(p: string) { return (await readFile(p, "utf8")).split("\n"); }