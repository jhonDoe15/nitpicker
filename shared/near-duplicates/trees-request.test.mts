import { describe, expect, it } from 'vitest';
import { normalizeTree } from './tree/shape.mts';
import { fileRequest } from './trees-request.mts';
import { tokenLabel } from './search/tokens.mts';
import { make } from './tree/nodes.mts';

const REFUSED = 'The trees request must be { root, files } with text values';

describe('a request for the trees of some files', () => {
  it('reads the root and the files', () => {
    const request = { root: '/work', files: ['a.go'], extra: true };

    expect(fileRequest(request)).toEqual({ root: '/work', files: ['a.go'] });
  });

  it.each([
    ['is no object', 'files'],
    ['is empty', undefined],
    ['has no root', { files: [] }],
    ['has no files', { root: '/work' }],
    ['has a root that is not text', { root: 1, files: [] }],
    ['has files that are no list', { root: '/work', files: 'a.go' }],
    ['has a file that is not text', { root: '/work', files: [1] }],
  ])('refuses a request that %s', (_name, request) => {
    expect(() => fileRequest(request)).toThrow(REFUSED);
  });
});

describe('a tree sent by another process', () => {
  const name = { kind: 'name', binding: 'free', value: 'a' };

  it('keeps the fields the comparison reads', () => {
    const call = { kind: 'call', start: 1, end: 2, commutes: true as const, children: [name] };

    expect(normalizeTree(call)).toEqual({ ...call, children: [{ ...name, children: [] }] });
  });

  it.each([
    ['a node with no kind', { children: [] }, 'every node needs a kind'],
    ['a missing child', { kind: 'call', children: [undefined] }, 'every node needs a kind'],
    ['too few children', { kind: 'return' }, 'return needs 1 children, got 0'],
    [
      'a body that is no block',
      { kind: 'do', children: [name, name] },
      'child 0 of do must be a block',
    ],
    ['a name without a binding', { kind: 'name' }, 'a name needs binding bound or free'],
  ])('refuses %s', (_name, node, reason) => {
    expect(() => normalizeTree(node)).toThrow(`near-duplicate tree: ${reason}`);
  });
});

describe('the label a node counts as', () => {
  it('counts a literal of no stated kind as a bare literal', () => {
    expect(tokenLabel(make('literal'))).toBe('l:');
  });
});
