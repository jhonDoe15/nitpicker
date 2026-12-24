import { describe, expect, it } from 'vitest';
import { scan, tokenAt } from './scanner.mts';

describe('scan', () => {
  it('refuses a syntax whose tokens have no group to name their kind', () => {
    expect(() => scan('a', /a/gu)).toThrow(
      new TypeError('A scanned token matched none of its groups'),
    );
  });
});

describe('tokenAt', () => {
  it('refuses a position past the last token', () => {
    expect(() => tokenAt([], 0)).toThrow(new RangeError('There is no token at 0'));
  });
});
