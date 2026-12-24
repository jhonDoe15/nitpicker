import { describe, expect, it } from 'vitest';
import { createKeyCache } from '../tree/keys.mts';
import { THRESHOLDS } from '../thresholds/thresholds.mts';
import { make } from '../tree/nodes.mts';
import { identifier } from '../test-support/trees.mts';
import { alignTrees } from './align.mts';
import { alignedSlots } from './lists.mts';

function evaluate(name: string) {
  return make('evaluate', [identifier(name)]);
}

describe('pairing two lists of statements', () => {
  it('pairs only statements at the same position when the lists are too long to search', () => {
    const length = Math.ceil(Math.sqrt(THRESHOLDS.maxListCells)) + 1;
    const same = Array.from({ length }, () => evaluate('a'));
    const shifted = [make('break'), ...same.slice(1)];

    const slots = alignedSlots(same, shifted, createKeyCache());

    expect(slots.filter((slot) => 'node' in slot)).toHaveLength(2);
  });
});

describe('aligning two trees', () => {
  const statement = (value: string) => make('statement', [], { value });

  it.each([
    [
      'write targets of different shapes',
      make('assign', [make('member', [identifier('a')], { value: 'x' }), identifier('b')]),
      make('assign', [make('index', [identifier('a'), identifier('i')]), identifier('b')]),
    ],
    ['a type against a value', make('type', [], { value: 'int' }), identifier('a')],
    ['statements of different shapes', statement('switch'), statement('try')],
  ])('counts one conflict for %s', (_name, left, right) => {
    expect(alignTrees(left, right).state.conflicts).toBe(1);
  });

  it('records a rename of bound names that have no spelling', () => {
    const bound = (value: string) => make('name', [], { binding: 'bound', value });

    const { state } = alignTrees(bound('a'), bound('b'));

    expect(state.renames).toEqual([{ kind: 'rename', a: bound('a'), b: bound('b') }]);
  });
});
