import { describe, expect, it } from 'vitest';
import { knipRunGroups } from '../knip-run.mts';

describe('knip run groups', () => {
  it('runs every config in one process on Node', () => {
    expect(knipRunGroups(['a', 'b', 'c'], { node: '22.0.0' })).toEqual([['a', 'b', 'c']]);
  });

  it('runs each config in its own process on Deno, which loads a package file only once', () => {
    expect(knipRunGroups(['a', 'b'], { node: '22.0.0', deno: '2.9.6' })).toEqual([['a'], ['b']]);
  });

  it('runs each config in its own process on Bun, which also loads a package file only once', () => {
    expect(knipRunGroups(['a', 'b'], { node: '22.0.0', bun: '1.4.4' })).toEqual([['a'], ['b']]);
  });
});
