import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export function f() { for (const [k, item] of items.entries()) { console.log(k, item.id); } }