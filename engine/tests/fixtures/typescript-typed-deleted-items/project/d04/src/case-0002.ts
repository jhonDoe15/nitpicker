import { Item, items, trash } from './store';
export function ids(itemsWithDeletedAt: Item[]) { for (const item of itemsWithDeletedAt) { console.log(item.id); } }