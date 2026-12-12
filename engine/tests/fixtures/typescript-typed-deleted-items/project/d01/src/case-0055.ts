import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export function f() { let i = 0; for (; i < items.length; i++) { console.log(items[i].id); } }