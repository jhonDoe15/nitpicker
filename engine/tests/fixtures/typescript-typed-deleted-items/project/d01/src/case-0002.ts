import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export const ids = getNonDeletedItems(items).map((item) => item.id);