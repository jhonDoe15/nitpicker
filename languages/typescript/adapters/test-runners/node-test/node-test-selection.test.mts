import { describe, expect, it } from 'vitest';
import { entryName } from './node-test.mts';

describe('the name of an entry a glob offers to exclude', () => {
  it.each([
    ['a directory entry', { name: 'node_modules' }, 'node_modules'],
    ['a path', 'src/a.test.js', 'src/a.test.js'],
  ])('reads %s', (_kind, entry, expected) => {
    expect(entryName(entry)).toBe(expected);
  });
});
