import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export async function f() { for await (const item of items) { console.log(item.id); } }