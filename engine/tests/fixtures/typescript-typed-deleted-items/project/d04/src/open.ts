import { Item, items, getItemsIncludingDeleted, withDeletedItems, trash } from './store';
export const o1 = getItemsIncludingDeleted().map((item) => item.id);
export const o2 = withDeletedItems().map((item) => item.label);
const everything = getItemsIncludingDeleted();
export const o3 = everything.filter((item) => item.label !== "");
export function o4() { for (const item of everything) { console.log(item.id); } }
export function o5(elementsIncludingDeleted: readonly Item[]) {
  return elementsIncludingDeleted.map((item) => item.id);
}
export function o6(list: readonly Item[]) { return list.map((item) => item.id); }
export const o7 = o6(getItemsIncludingDeleted());
export const o8 = o6(everything);
export function o9(list: readonly Item[]) { return list.map((item) => item.label); }
export const o10 = o9(getItemsIncludingDeleted());
export const o11 = o9(items);
export const o12 = (list: readonly Item[]) => Array.from(list.values()).map((item) => item.id);
export const o13 = o12(withDeletedItems());
export class K { m(list: readonly Item[]) { return list.map((item) => item.id); } }
export const o14 = new K().m(getItemsIncludingDeleted());
export function o15(a: number, list: readonly Item[]) { return list.map((item) => item.id); }
export const o16 = o15(1, getItemsIncludingDeleted());
export const o17 = o15(2, items);
export function o18(list: readonly Item[]) { return list.map((item) => item.id); }
let mutable = getItemsIncludingDeleted();
export const o19 = mutable.map((item) => item.id);
const a1 = getItemsIncludingDeleted(); const a2 = a1; const a3 = a2;
export const o20 = a3.map((item) => item.id);
export const o21 = a2.map((item) => item.id);
export const o22 = (trash as readonly Item[]).map((item) => item.id);
