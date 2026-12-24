import { Item, NonDeleted, items, isLive } from './store';
declare const bySlot: Record<string, Item>;
declare const bySlotIncludingDeleted: Record<string, Item>;
function all(slots: Record<string, Item>) { return Object.values(slots).map((item) => item.id); }
function some(slots: Record<string, Item>) { return Object.values(slots).map((item) => item.id); }
export const a = all(bySlotIncludingDeleted);
export const b = some(bySlotIncludingDeleted);
export const c = some(bySlot);
export const d = Object.values(bySlotIncludingDeleted).map((item) => item.id);
export const e = Object.values(items.filter((item) => !item.isDeleted)).map((item) => item.id);
