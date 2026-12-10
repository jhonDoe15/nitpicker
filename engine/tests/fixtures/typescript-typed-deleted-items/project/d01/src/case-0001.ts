import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export const ids = items.filter((item) => !item.isDeleted).map((item) => item.id);