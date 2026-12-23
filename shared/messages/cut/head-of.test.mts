import { describe, expect, it } from 'vitest';
import { headOf } from './head-of.mts';

describe('headOf', () => {
  it('cuts at the given length', () => {
    expect(headOf('abcdef', 3)).toBe('abc');
  });

  it('never leaves half of a surrogate pair', () => {
    expect(headOf('ab\u{1F600}cd', 3)).toBe('ab');
    expect(headOf('ab\u{1F600}cd', 4)).toBe('ab\u{1F600}');
  });
});
