import type { Pair } from './pages';
export function read(pair: Pair, rows: Row[]) { return pair.rest.map((file) => rows.filter((row) => row.id === file.id)); }
