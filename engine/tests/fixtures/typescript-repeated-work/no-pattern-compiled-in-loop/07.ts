import path from "node:path";
export function each(files: string[], patterns: string[]) { return files.map((file, i) => path.matchesGlob(file, patterns[i] ?? "")); }