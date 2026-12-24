import { describe, expect, it } from 'vitest';
import { analyzersOf } from './analyzers.mts';

describe('analyzersOf', () => {
  it('keeps the named entries of a list and reads anything else as none', () => {
    expect(analyzersOf([{ name: 'a' }, { name: 1 }, 'b'])).toEqual([{ name: 'a' }]);
    expect(analyzersOf({ name: 'a' })).toEqual([]);
  });
});
