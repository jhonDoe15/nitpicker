import path from "node:path";
export function one(file: string, pattern: string) { return path.matchesGlob(file, pattern); }