import { createRequire } from 'node:module';
const loaded = new Map<string, unknown>();
function typescript() { const known = loaded.get('api'); if (known !== undefined) return known; const found = createRequire(import.meta.url)('typescript'); loaded.set('api', found); return found; }
export function names(files: string[]) { return files.map((file) => String(typescript()) + file); }