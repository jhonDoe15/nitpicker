import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export function ids(list: readonly NonDeleted<Item>[]) { return list.map((item) => item.id); }