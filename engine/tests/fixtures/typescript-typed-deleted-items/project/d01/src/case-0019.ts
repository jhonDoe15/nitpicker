import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export function f() { for (let i = 0; i < items.length; i++) { items[i].isDeleted = true; } }