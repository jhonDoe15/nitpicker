import { describe, expect, test } from 'vitest';
import { shortened, splitAtFirst } from './cut.mts';

describe('shortened', () => {
  test('keeps text within the limit', () => {
    expect(shortened('abc', 3, '...')).toBe('abc');
  });

  test('never cuts a surrogate pair in half', () => {
    expect(shortened('a😀bc', 2, '…')).toBe('a😀…');
  });
});

describe('splitAtFirst', () => {
  test.each([
    ['key=a=b', ['key', 'a=b']],
    ['key=', ['key', '']],
    ['key', ['key', undefined]],
  ])('cuts %s at the first separator', (text, parts) => {
    expect(splitAtFirst(text, '=')).toEqual(parts);
  });
});
