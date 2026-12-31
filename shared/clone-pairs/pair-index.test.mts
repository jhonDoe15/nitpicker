import { describe, expect, it } from 'vitest';
import { firstPerPair, pairIndex } from './pair-index.mts';
import {
  sameSides as same,
  seededClones,
  type SeededClone,
} from './test-support/seeded-clones.mts';

function keepFirstOfAll(items: readonly SeededClone[]): SeededClone[] {
  const kept: SeededClone[] = [];
  for (const item of items) {
    if (!kept.some((other) => same(item, other))) {
      kept.push(item);
    }
  }
  return kept;
}

const pair = (first: string, second: string) => ({
  first: { file: first },
  second: { file: second },
});

describe('clone pair index', () => {
  it('finds the items of one pair of files, in either order, and nothing else', () => {
    const items = [pair('a', 'b'), pair('b', 'a'), pair('a', 'c'), pair('a', 'a'), pair('ab', '')];
    const find = pairIndex(items);

    expect([find(pair('b', 'a')), find(pair('a', 'a')), find(pair('c', 'd'))]).toEqual([
      [pair('a', 'b'), pair('b', 'a')],
      [pair('a', 'a')],
      [],
    ]);
  });

  it('keeps the same items in the same order as comparing with every kept item', () => {
    const items = seededClones(3_000, 40, 11);

    expect(items.filter(firstPerPair(same))).toEqual(keepFirstOfAll(items));
  });

  it('compares an item only with the kept items of its own pair of files', () => {
    const items = seededClones(20_000, 300, 13);
    let comparisons = 0;
    const counted = (left: SeededClone, right: SeededClone) => {
      comparisons += 1;
      return same(left, right);
    };

    items.filter(firstPerPair(counted));

    expect(comparisons).toBeLessThan(items.length * 10);
  });
});
