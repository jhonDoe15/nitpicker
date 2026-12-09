import { Item, items, trash } from './store';
export function ids(elementsIncludingDeleted: Item[]) { for (const item of elementsIncludingDeleted) { console.log(item.id); } }