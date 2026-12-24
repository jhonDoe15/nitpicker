import { expect, it } from 'vitest';
import { constantComparison } from './constant-comparisons.mts';

it('compares nothing in a term without two sides', () => {
  expect(
    constantComparison({ kind: 'binary', value: '===', children: [], range: undefined }),
  ).toBeUndefined();
});
