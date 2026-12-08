import { minimatch, Minimatch } from "minimatch";
export function each(files: string[], pattern: string) { return files.filter((file) => minimatch(file, pattern, { dot: true })); }