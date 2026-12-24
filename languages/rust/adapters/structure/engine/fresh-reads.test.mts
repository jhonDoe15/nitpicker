import { describe, expect, it } from 'vitest';
import type { TreeNode } from '../../../../../shared/near-duplicates/tree/tree-types.mts';
import { withFreshReads } from './fresh-reads.mts';

const leaf = (kind: string, value?: string): TreeNode => ({ kind, value, children: [] });

describe('values that are read anew each time', () => {
  it('marks a read of a changing `self` and leaves an operator with no name alone', () => {
    const tree = { kind: 'binary', children: [leaf('this'), leaf('name', 'limit')] };
    const unit = {
      id: 'a',
      file: 'a.rs',
      name: 'f',
      final: false,
      start: 1,
      end: 1,
      tokens: 1,
      tree,
      changing: ['self'],
    };

    expect(withFreshReads(unit).tree).toEqual({
      kind: 'binary',
      children: [
        { kind: 'this', children: [], unstable: true },
        { kind: 'name', value: 'limit', children: [] },
      ],
    });
  });
});
