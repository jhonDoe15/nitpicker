import picomatch from "picomatch";
export function each(files: string[], pattern: string) { const isMatch = picomatch(pattern); return files.filter((file) => isMatch(file)); }