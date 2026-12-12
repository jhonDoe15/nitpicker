import path from "node:path";
export function each(files: string[], pattern: string) { let glob = pattern; for (const file of files) { glob = `${glob}/**`; path.matchesGlob(file, glob); } }