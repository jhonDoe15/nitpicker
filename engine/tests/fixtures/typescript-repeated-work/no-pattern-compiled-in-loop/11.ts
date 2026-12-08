import { minimatch, Minimatch } from "minimatch";
export function each(files: string[], pattern: string) { const matcher = new Minimatch(pattern); return files.filter((file) => matcher.match(file)); }