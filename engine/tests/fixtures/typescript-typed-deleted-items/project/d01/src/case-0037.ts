import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export const a = items.filter((x) => x.isDeleted).map((item) => item.id);