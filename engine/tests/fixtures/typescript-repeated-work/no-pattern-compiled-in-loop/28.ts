import picomatch from "picomatch";
export function each(files: string[], pattern: string) { return files.filter((file) => picomatch.isMatch(file, pattern)); }