import { sameMeaning } from '../../../near-duplicates/align/meaning.mts';
import type { NearPair } from '../near-types.mts';

export function convertsOtherTypes([here, other]: NearPair): boolean {
  const [left, right] = [here.converts, other.converts];
  if (left === undefined || right === undefined) {
    return false;
  }
  return (
    !sameMeaning(left.from, right.from) ||
    ((left.foreign || right.foreign) && !sameMeaning(left.to, right.to))
  );
}
