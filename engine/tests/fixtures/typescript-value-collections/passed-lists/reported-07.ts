import * as pages from './pages';
pages.PAGES.push(more);
export function read(rows: Row[]) { return pages.PAGES.map(({ id }) => rows.filter((row) => row.id === id)); }
