import { PAGES } from './pages';
const pages: readonly Page[] = PAGES;
export function read(rows: Row[]) { return pages.map(({ id }) => rows.filter((row) => row.id === id)); }
