import { describe, expect, it } from 'vitest';
import { bagSimilarity } from './member-keys.mts';

describe('bagSimilarity', () => {
  it.each([
    [[], [], 0],
    [['a', 'b'], ['a', 'b'], 1],
    [['a', 'a', 'b'], ['a', 'c'], 0.4],
    [['a'], [], 0],
  ])('rates %j against %j as %s', (left, right, expected) => {
    expect(bagSimilarity(left, right)).toBe(expected);
  });
});
