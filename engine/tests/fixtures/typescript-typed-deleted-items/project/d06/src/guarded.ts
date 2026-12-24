import { Item, items, shapes, getNonDeletedItems } from './store';
export const a = items.filter((item) => !item.isDeleted).map((item) => item.id);
export const b = items.find((item) => item.id === "x" && !item.isDeleted);
export const c = getNonDeletedItems(items).map((item) => item.label);
export function d() { for (const item of items) { if (item.isDeleted) { continue; } console.log(item.id); } }
export function e(list: readonly Item[]) { return list.some((item) => !item.isDeleted && item.label === "a"); }
export function f(list: Item[]) { return list.every((item) => item.isDeleted === false); }
export const h = shapes.filter((shape) => !shape.isDeleted).length;
export const j = shapes.filter((shape) => !shape.isDeleted).map((shape) => shape.id);
export const k = shapes.find((shape) => shape.id === "b" && !shape.isDeleted);
export const l = shapes.every((shape) => !shape.isDeleted);
export const i = shapes.some((shape) => !shape.isDeleted && shape.id === "a");
export const g = (list: readonly Item[]): Item | undefined => list.find((item) => !item.isDeleted);
