import { describe, expect, it } from 'vitest';
import { clippedText } from './clipped-text.mts';

describe('clippedText', () => {
  it.each([
    ['keeps text within the length', 'abc', 'abc'],
    ['cuts longer text and marks the cut', 'abcd', 'abc...'],
    ['keeps both halves of a surrogate pair together', 'ab😀cd', 'ab😀...'],
    ['counts a surrogate pair as one character', 'ab😀', 'ab😀'],
  ])('%s', (_name, text, expected) => {
    expect(clippedText(text, 3)).toBe(expected);
  });
});
