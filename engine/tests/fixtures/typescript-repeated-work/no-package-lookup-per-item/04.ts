import { createRequire } from 'node:module';
let api: unknown;
function typescript() { api ??= createRequire(import.meta.url)('typescript'); return api; }
export function names(files: string[]) { return files.map((file) => String(typescript()) + file); }