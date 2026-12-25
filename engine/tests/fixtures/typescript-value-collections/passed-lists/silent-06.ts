import { PAGES } from './pages';
export function read(rows: Row[]) { return PAGES.map(({ id }) => rows.filter((row) => row.id === id)); }
