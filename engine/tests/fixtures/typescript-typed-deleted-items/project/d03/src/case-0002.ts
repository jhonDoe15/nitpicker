import { elements } from './store';
export function at(frameId: string) {
  for (let index = elements.length - 1; index >= 0; index--) {
    const element = elements[index];
    if (element.frameId === frameId) {
      return index + 1;
    }
  }
  return -1;
}