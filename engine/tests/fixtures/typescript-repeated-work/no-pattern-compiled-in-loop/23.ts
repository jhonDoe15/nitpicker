import path from "node:path";
export function each(files: string[], pattern: string) { for (const file of files) { if (path.posix.matchesGlob(file, pattern)) return file; } return undefined; }