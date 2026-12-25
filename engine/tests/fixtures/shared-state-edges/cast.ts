import { expect, it } from 'vitest';

const calls = [] as string[]; // shared
const seen = {} satisfies Record<string, number>; // shared

it('records a call', () => {
  calls.push('a');
  seen['a'] = 1;
  expect(calls).toHaveLength(1);
});

it('finds no call', () => {
  expect(calls).toHaveLength(0);
  expect(seen).toEqual({});
});
