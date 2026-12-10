declare function resolve(name: string): string;
export function names(files: string[]) { return files.map(() => resolve('typescript')); }