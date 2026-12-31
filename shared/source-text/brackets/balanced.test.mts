import { describe, expect, it } from 'vitest';
import { BRACES, PARENTHESES, balancedEnd } from './balanced.mts';

describe('balancedEnd', () => {
  it('finds the bracket that closes the one at the offset, past nested pairs', () => {
    const text = 'call(a(b), c) { if (x) { y(); } }';

    expect(balancedEnd(text, 4, PARENTHESES)).toBe(12);
    expect(balancedEnd(text, 14, BRACES)).toBe(32);
    expect(balancedEnd(text, 23, BRACES)).toBe(30);
    expect(balancedEnd(')b(a)', 0, [')', '('])).toBe(2);
    expect(balancedEnd('<a<b>>', 0, ['<', '>'])).toBe(5);
  });

  it('gives the length for an unclosed bracket and the offset for a start that is no bracket', () => {
    expect(balancedEnd('f(a(b)', 1, PARENTHESES)).toBe(6);
    expect(balancedEnd('f(a)', 0, PARENTHESES)).toBe(0);
    expect(balancedEnd('f(a)', 9, PARENTHESES)).toBe(4);
    expect(balancedEnd('«a»', 0, ['«', '»'])).toBe(3);
  });

  it('reads only up to the closing bracket, so many short pairs in a large text stay cheap', () => {
    const text = '{}'.repeat(100_000);
    const opens = Array.from({ length: 100_000 }, (_, pair) => pair * 2);

    expect(opens.every((open) => balancedEnd(text, open, BRACES) === open + 1)).toBe(true);
  });
});
