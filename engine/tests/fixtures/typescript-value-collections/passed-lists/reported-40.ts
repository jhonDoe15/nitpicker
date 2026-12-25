import type { Pair } from './pages';
export function read({ ...files }: Pair, rows: Row[]) { return files.map((file) => rows.filter((row) => row.id === file.id)); }
