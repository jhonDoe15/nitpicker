import { describe, expect, it } from 'vitest';
import {
  overlaps,
  sameSides,
  seededClones,
  type SeededClone,
} from '../../../../shared/clone-pairs/test-support/seeded-clones.mts';
import { distinctPairs } from '../cpd-duplicates.mts';

const TIME_BUDGET_MS = 2_000;

function distinctByComparingAll(clones: readonly SeededClone[]): SeededClone[] {
  const kept: SeededClone[] = [];
  for (const clone of clones) {
    if (!(overlaps(clone.first, clone.second) || kept.some((other) => sameSides(clone, other)))) {
      kept.push(clone);
    }
  }
  return kept;
}

describe('distinct CPD clones', () => {
  it('keeps the same clones in the same order as comparing with every kept clone', () => {
    const clones = seededClones(4_000, 60, 23);

    expect(clones.filter(distinctPairs())).toEqual(distinctByComparingAll(clones));
  });

  it('dedupes thousands of clone pairs over hundreds of generated files within the budget', () => {
    const clones = seededClones(30_000, 230, 29);
    const started = performance.now();

    expect(clones.filter(distinctPairs())).toHaveLength(11_629);
    expect(performance.now() - started).toBeLessThan(TIME_BUDGET_MS);
  });
});
