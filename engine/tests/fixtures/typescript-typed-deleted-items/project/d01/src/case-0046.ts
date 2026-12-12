import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export const tuple: [Item, Item] = [items[0]!, items[1]!];
export const a = tuple.map((item) => item.id);