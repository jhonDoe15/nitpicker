import { Item, items, trash } from './store';
export function ids() { for (const item of items) { console.log(item.id); } }