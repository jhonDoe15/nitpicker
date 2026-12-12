import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export function show() { for (const item of items.filter(isLive)) { console.log(item.id); } }