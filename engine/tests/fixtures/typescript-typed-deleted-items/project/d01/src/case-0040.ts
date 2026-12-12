import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export const a = items.map((item) => keepAlive(item));
declare function keepAlive(i: Item): string;