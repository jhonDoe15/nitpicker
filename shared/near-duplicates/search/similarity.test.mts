import { describe, expect, it } from 'vitest';
import { prepareUnit } from '../engine.mts';
import { javascriptUnits } from '../test-support/javascript.mts';
import { similarityPairs } from './similarity.mts';
import { createVocabulary } from './tokens.mts';

const LONG_ARGUMENTS = Array.from({ length: 60 }, (_, index) => `part${String(index)}`).join(', ');

function sourceOf(first: string, second: string): string {
  return `
function wide(source) { return combine(source, ${LONG_ARGUMENTS}); }
function narrowFirst(source) { return merge(source, ${first}); }
function narrowSecond(source) { return merge(source, ${second}); }
`;
}

const EQUAL_LENGTHS = sourceOf('1, 2, 3', '4, 5, 6');
const SECOND_SHORTER = sourceOf('1, 2, 3, 4', '4, 5');

function prepared(source: string) {
  const tokensOf = createVocabulary();
  return javascriptUnits(source).map((unit) => prepareUnit(unit, tokensOf));
}

describe('similarity pairs', () => {
  it('pairs only the functions of a group whose lengths fit, in either position order', () => {
    const units = prepared(EQUAL_LENGTHS);

    expect([...similarityPairs(units, () => true, new Set())]).toEqual([5]);
  });

  it('pairs a shorter function with an earlier longer one', () => {
    const units = prepared(SECOND_SHORTER);

    expect([...similarityPairs(units, () => true, new Set())]).toEqual([5]);
  });

  it('pairs a function in scope with a partner that is not in scope', () => {
    const units = prepared(EQUAL_LENGTHS);

    expect([
      [...similarityPairs(units, (position) => position === 2, new Set())],
      [...similarityPairs(units, (position) => position === 1, new Set())],
      [...similarityPairs(units, (position) => position === 0, new Set())],
    ]).toEqual([[5], [5], []]);
  });

  it('keeps a known pair without asking again', () => {
    const units = prepared(EQUAL_LENGTHS);

    expect([...similarityPairs(units, () => true, new Set([7]))]).toEqual([7, 5]);
  });
});
