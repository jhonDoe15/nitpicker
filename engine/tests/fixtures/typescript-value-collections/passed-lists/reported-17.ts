import { FILLED } from './pages';
export function read(rows: Row[]) { return FILLED.list.map(({ id }) => rows.filter((row) => row.id === id)); }
