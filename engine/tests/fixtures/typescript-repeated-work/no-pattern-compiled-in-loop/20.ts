import micromatch from "micromatch";
export function each(files: string[], patterns: string[]) { return files.filter((file) => micromatch.isMatch(file, ...patterns)); }