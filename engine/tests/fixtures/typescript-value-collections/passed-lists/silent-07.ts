import { NAMED } from './pages';
export function read(rows: Row[]) { return NAMED.map(({ id }) => rows.filter((row) => row.id === id)); }
