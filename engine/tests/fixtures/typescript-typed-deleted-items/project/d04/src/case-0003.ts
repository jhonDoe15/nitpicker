import { Item, items, trash } from './store';
export function ids(withDeletedAtLeast: Item[]) { return withDeletedAtLeast.map((item) => item.id); }