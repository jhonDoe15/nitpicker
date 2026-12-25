import type { Pair } from './pages';
export function read(pair: Pair, rows: Row[]) { return pair.all.map((file) => rows.filter((row) => row.id === file.id)); }
