import { describe, expect, it } from 'vitest';
import { stronglyConnected } from './strongly-connected.mts';

describe('strongly connected components', () => {
  it('finds the groups of more than one node that reach each other', () => {
    expect(
      stronglyConnected(
        ['a', 'b', 'c', 'd'],
        [
          { source: 'a', target: 'b' },
          { source: 'b', target: 'a' },
          { source: 'b', target: 'c' },
        ],
      ),
    ).toEqual([['a', 'b']]);
  });

  it('finds a three-node ring and leaves out edges to unknown nodes', () => {
    expect(
      stronglyConnected(
        ['c', 'b', 'a'],
        [
          { source: 'a', target: 'b' },
          { source: 'b', target: 'c' },
          { source: 'c', target: 'a' },
          { source: 'c', target: 'x' },
        ],
      ),
    ).toEqual([['a', 'b', 'c']]);
  });

  it('orders the groups by their first node, whatever order they are found in', () => {
    expect(
      stronglyConnected(
        ['d', 'c', 'b', 'a'],
        [
          { source: 'd', target: 'c' },
          { source: 'c', target: 'd' },
          { source: 'b', target: 'a' },
          { source: 'a', target: 'b' },
          { source: 'c', target: 'b' },
        ],
      ),
    ).toEqual([
      ['a', 'b'],
      ['c', 'd'],
    ]);
  });
});
