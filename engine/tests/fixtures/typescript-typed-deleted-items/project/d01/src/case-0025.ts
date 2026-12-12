import { Item, NonDeleted, items, shapes, getNonDeletedItems, isLive, notDeleted, stats } from './store';
export function frameIndex(frameId: string) {
  for (let index = items.length - 1; index >= 0; index--) {
    const item = items[index];
    if (item.id === frameId) {
      return index;
    } else if (item.groupId === frameId) {
      return index + 1;
    }
  }
  return -1;
}