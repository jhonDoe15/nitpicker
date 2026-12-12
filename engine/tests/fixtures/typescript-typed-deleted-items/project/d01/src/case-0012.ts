import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export function mark() { for (const item of items) { item.isDeleted = true; } }