import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export function f() { let item: Item; for (item of items) { console.log(item.id); } }