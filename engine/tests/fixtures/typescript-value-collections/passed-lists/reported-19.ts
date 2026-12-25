import { SWAPPED } from './pages';
export function read(rows: Row[]) { return SWAPPED.map(({ id }) => rows.filter((row) => row.id === id)); }
