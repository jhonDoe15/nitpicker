import { Item, NonDeleted, items, isLive } from './store';
export function ids(out: string[], live: readonly NonDeleted<Item>[]) {
  for (const { id } of items) { out.push(id); }
  for (const { id: key } of items) { out.push(key); }
  for (const { id, isDeleted } of items) { if (!isDeleted) { out.push(id); } }
  for (const { id, isDeleted: gone } of items) { if (!gone) { out.push(id); } }
  for (const { id } of live) { out.push(id); }
  for (const { id } of items.filter(isLive)) { out.push(id); }
  for (const { id, ...rest } of items) { if (!isLive(rest)) { continue; } out.push(id); }
  for (const [first] of [items]) { out.push(first!.id); }
}
export const names = items.filter(({ isDeleted: gone }) => !gone).map((item) => item.id);
