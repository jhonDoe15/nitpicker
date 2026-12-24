import { describe, expect, it } from 'vitest';
import { parsePositiveNumber } from '../numbers.mts';

describe('parsePositiveNumber', () => {
  it('reads a positive number from text', () => {
    expect(parsePositiveNumber('7.5', '--limit')).toBeCloseTo(7.5);
  });

  it.each(['many', 'Infinity', '0', '-3'])('refuses %s', (value) => {
    expect(() => parsePositiveNumber(value, '--limit')).toThrow(
      new TypeError('--limit must be a positive number'),
    );
  });
});
