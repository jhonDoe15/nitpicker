import * as pages from './pages';
export function read(rows: Row[]) { return pages.PAGES.map(({ id }) => rows.filter((row) => row.id === id)); }
