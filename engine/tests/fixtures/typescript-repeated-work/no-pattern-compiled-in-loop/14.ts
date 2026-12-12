import path from "node:path";
export function each(files: string[], options: { glob: string }) { for (const file of files) { options.glob = file; path.matchesGlob(file, options.glob); } }