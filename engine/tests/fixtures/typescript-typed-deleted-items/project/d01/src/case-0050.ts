import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export function f() { for (const item of items.values()) { console.log(item.id); } }