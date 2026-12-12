import minimatch from "minimatch";
export function each(files: string[], root: string) { return files.map((file) => minimatch.makeRe(root + "/**")); }