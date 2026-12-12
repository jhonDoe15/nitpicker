const PACKAGE = 'typescript/package.json';
export function names(files: string[]) { return files.map((file) => import.meta.resolve(PACKAGE) + file); }