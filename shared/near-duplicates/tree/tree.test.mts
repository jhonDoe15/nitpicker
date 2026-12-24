import { describe, expect, it } from 'vitest';
import { KEY_MODES, keyOf } from './keys.mts';
import { make, present } from './nodes.mts';

describe('keyOf', () => {
  it('labels a bound name without a value as bound, and a literal without a kind', () => {
    const tree = make('block', [make('name', [], { binding: 'bound' }), make('literal', [])]);

    expect(keyOf(tree, KEY_MODES.shape)).toBe('(block(b)(l:=undefined))');
  });
});

describe('present', () => {
  it('refuses a node the tree shape guarantees', () => {
    expect(() => {
      present(undefined);
    }).toThrow(new TypeError('near-duplicate tree: a node the tree shape guarantees is missing'));
  });
});
