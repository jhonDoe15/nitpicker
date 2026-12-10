import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export function f(list: readonly (Item | null)[]) { return list.map((item) => item?.id); }