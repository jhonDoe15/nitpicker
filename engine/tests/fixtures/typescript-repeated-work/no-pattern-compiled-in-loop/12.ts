import { minimatch, Minimatch } from "minimatch";
export function each(files: string[], patterns: string[]) { return patterns.map((pattern) => minimatch.match(files, pattern)); }