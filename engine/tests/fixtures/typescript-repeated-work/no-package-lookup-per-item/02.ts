import { createRequire } from 'node:module';
const api = createRequire(import.meta.url)('typescript');
export function names(files: string[]) { return files.map((file) => api.name(file)); }