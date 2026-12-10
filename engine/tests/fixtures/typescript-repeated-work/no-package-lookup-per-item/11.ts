import { createRequire } from 'node:module';
function typescript() { return createRequire(import.meta.url)('typescript'); }
export function names(files: string[]) { return files.map((file) => String(typescript()) + file); }