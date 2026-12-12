import { Item, items, trash } from './store';
export function ids(withDeleted: Item[]) { return withDeleted.map((item) => item.id); }