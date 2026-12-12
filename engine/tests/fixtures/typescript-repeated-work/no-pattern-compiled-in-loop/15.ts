import path from "node:path";
export function each(files: string[]) { for (const file of files) { path.matchesGlob(file, next()); } }
declare function next(): string;