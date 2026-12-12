import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export const labels = items.map((item) => { return item.isDeleted ? "" : item.label; });