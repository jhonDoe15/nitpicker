import { matchesGlob } from "node:path";
export function each(files: string[]) { return files.some((file) => matchesGlob(file, "**/*.ts")); }