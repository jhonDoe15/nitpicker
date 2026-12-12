import { Item, items, trash } from './store';
export function ids(rowsIncludeDeletedRows: Item[]) { return rowsIncludeDeletedRows.map((item) => item.id); }