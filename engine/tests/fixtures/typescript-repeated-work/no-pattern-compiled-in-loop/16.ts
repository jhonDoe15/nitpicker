import path from "node:path";
export function each(files: string[], pattern: string) { for (const file of files) { const check = () => path.matchesGlob(file, pattern); register(check); } }
declare function register(check: () => boolean): void;