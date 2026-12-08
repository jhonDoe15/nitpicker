import path from "node:path";
export function each(files: string[], pattern: string) { return files.filter((file) => path.join(file, pattern)); }