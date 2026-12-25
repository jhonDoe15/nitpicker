import { LOADED } from './pages';
export function read(rows: Row[]) { return LOADED.map(({ id }) => rows.filter((row) => row.id === id)); }
