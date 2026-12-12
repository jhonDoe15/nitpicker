import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export const a = items.map((item) => { const isDeleted = 1; return item.id + isDeleted; });