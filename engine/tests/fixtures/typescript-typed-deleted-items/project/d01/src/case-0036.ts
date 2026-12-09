import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export const a = items.filter(Boolean).map((item) => item.id);