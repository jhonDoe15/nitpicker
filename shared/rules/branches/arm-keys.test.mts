import { describe, expect, it } from 'vitest';
import { identifier } from '../../near-duplicates/test-support/trees.mts';
import { NONE, make } from '../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../near-duplicates/tree/tree-types.mts';
import { branchKey, declaredNames } from './arm-keys.mts';

function bound(value: string): TreeNode {
  return identifier(value, 'bound');
}

function declaration(value: string): TreeNode {
  return make('declare', [NONE, bound(value), NONE]);
}

function used(value: string): TreeNode {
  return make('evaluate', [bound(value)]);
}

describe('the key of a branch arm', () => {
  const arm = (value: string) => make('block', [declaration(value), used(value)]);

  it('ignores the spelling of a local of the arm', () => {
    expect(branchKey(arm('a'))).toBe(branchKey(arm('b')));
  });

  it('keeps apart arms that read different names from outside', () => {
    expect(branchKey(used('a'))).not.toBe(branchKey(used('b')));
  });

  it('keeps the spelling of a name used before the arm declares it', () => {
    const early = (value: string) => make('block', [used(value), declaration(value)]);

    expect(branchKey(early('a'))).not.toBe(branchKey(early('b')));
  });

  it('treats a declaration with no block round it as local to itself', () => {
    expect(branchKey(declaration('a'))).toBe(branchKey(declaration('b')));
  });

  it('reads the name a catch declares', () => {
    const caught = make('statement', [bound('error'), make('block')], { value: 'catch' });

    expect(declaredNames(caught)).toEqual(new Set(['error']));
  });
});
