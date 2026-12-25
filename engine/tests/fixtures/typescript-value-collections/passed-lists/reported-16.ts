import { GROWN } from './pages';
export function read(rows: Row[]) { return GROWN.map(({ id }) => rows.filter((row) => row.id === id)); }
