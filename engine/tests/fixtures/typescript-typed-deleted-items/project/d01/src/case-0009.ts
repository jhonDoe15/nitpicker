import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export const ids = items.filter(isLive).map((item) => item.id);