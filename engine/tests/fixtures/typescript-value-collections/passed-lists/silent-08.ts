import { EACH } from './pages';
export function read(rows: Row[]) { return EACH.map(({ id }) => rows.filter((row) => row.id === id)); }
