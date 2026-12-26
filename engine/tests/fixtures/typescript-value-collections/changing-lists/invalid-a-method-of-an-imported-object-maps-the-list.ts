import path from 'node:path';
export function all(files: string[], ids: string[]) { for (const id of ids) { if (!new Set(files.map((file) => path.resolve(file))).has(id)) { use(id); } } }
