import { createRequire } from 'node:module';
const cache: { api?: unknown } = {};
function typescript() { cache.api = createRequire(import.meta.url)('typescript'); return cache.api; }
export function names(files: string[]) { return files.map((file) => String(typescript()) + file); }