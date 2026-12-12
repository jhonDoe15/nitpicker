export function each(files: string[], pattern: string) { return files.filter((file) => matchesGlob(file, pattern)); }
declare function matchesGlob(file: string, pattern: string): boolean;