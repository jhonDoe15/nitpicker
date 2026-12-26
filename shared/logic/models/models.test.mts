import { describe, expect, it } from 'vitest';
import { decideSync } from '../sync/decide-sync.mts';
import { binary, integer, name, number } from '../test-support/build.mts';
import { variable } from '../test-support/typed.mts';
import { modelReason } from './models.mts';
import type { ModelName, Term } from '../typed/term-types.mts';

const modelled = (value: string, model: ModelName): Term => ({ ...name(value), model });
const atLeast = (left: Term, bound: number): Term => binary('>=', left, number(bound));
const below = (left: Term, bound: number): Term => binary('<', left, number(bound));

describe('deciding with value models', () => {
  it.each([
    ['a size is never negative', atLeast(modelled('s', 'size'), 0), 'true'],
    ['an index search is at least -1', atLeast(modelled('i', 'index'), -1), 'true'],
    ['an index search may be -1', atLeast(modelled('i', 'index'), 0), 'open'],
    ['a random number is below 1', below(modelled('r', 'random'), 1), 'true'],
    ['a random number is not negative', below(modelled('r', 'random'), 0), 'false'],
    ['an absolute value is never negative', below(modelled('a', 'absolute'), 0), 'false'],
    ['a stable call has no bounds', atLeast(modelled('s', 'stable'), 0), 'open'],
  ])('knows that %s', (_case, query, expected) => {
    expect(decideSync([], query)).toBe(expected);
  });

  it('bounds a size held in a fixed-width integer', () => {
    const size: Term = { ...variable('n'), model: 'size' };

    expect(decideSync([], atLeast(size, 0))).toBe('true');
    expect(decideSync([], atLeast(integer(size), 1))).toBe('open');
  });

  it('names the reason of the first bounded model', () => {
    const terms = [atLeast(modelled('s', 'stable'), 0), atLeast(modelled('i', 'index'), 0)];

    expect([modelReason(terms), modelReason([])]).toEqual([
      'an index search returns -1 or a position',
      undefined,
    ]);
  });
});
