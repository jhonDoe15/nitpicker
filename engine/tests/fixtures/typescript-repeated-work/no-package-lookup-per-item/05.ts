import { createRequire } from 'node:module';
export function names(files: string[]) { return files.map((file) => createRequire(file).resolve('typescript')); }