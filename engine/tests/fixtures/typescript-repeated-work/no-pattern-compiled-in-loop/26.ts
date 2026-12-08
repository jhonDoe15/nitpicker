import { minimatch, Minimatch } from "minimatch";
export function each(files: string[], pattern: string) { for (const file of files) { new Minimatch(pattern).match(file); } }