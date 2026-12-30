import { describe, expect, it } from 'vitest';
import { bagOf, bagSimilarity, neutralToken, tokenWords } from './member-keys.mts';

function bag(tokens: readonly string[]) {
  return bagOf(tokens.map((token) => [token, 1]));
}

describe('bagSimilarity', () => {
  it.each([
    [[], [], 0],
    [['a', 'b'], ['a', 'b'], 1],
    [['a', 'a', 'b'], ['a', 'c'], 0.4],
    [['a'], [], 0],
  ])('rates %j against %j as %s', (left, right, expected) => {
    expect(bagSimilarity(bag(left), bag(right))).toBe(expected);
  });
});

describe('neutralToken', () => {
  it.each([
    ['readUserName', 'read-name'],
    ['user', '$'],
    ['2:user list', 'string:list'],
    ['2:Other list', '2:Other list'],
    ['OtherList', 'other-list'],
    ['=>', '=>'],
  ])('writes %s as %s in a module about users', (token, expected) => {
    expect(neutralToken(tokenWords(token), new Set(['user']))).toBe(expected);
  });
});
