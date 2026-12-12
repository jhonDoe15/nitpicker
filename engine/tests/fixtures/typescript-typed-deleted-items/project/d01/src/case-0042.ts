import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export const a = items.map((item) => filterVisible(item.id));
declare function filterVisible(i: string): string;