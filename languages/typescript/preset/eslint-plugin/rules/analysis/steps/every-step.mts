import { appendAll } from '../../../../../../../shared/lists/lists.mts';

export type Step<Item> = boolean | readonly Item[];

export function everyStep<Item>(
  start: Item,
  maxDepth: number,
  stepOf: (item: Item) => Step<Item>,
): boolean {
  const pending = [{ item: start, depth: 0 }];
  for (const { item, depth } of pending) {
    const step = depth <= maxDepth && stepOf(item);
    if (step === false) {
      return false;
    }
    if (step !== true) {
      appendAll(
        pending,
        step.map((next) => ({ item: next, depth: depth + 1 })),
      );
    }
  }
  return true;
}
