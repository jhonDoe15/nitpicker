import { describe, expect, it } from 'vitest';
import { captured, lookup } from './captures.mts';

describe('captured', () => {
  it('returns the text of a group that took part and an empty text for one that did not', () => {
    expect(captured(['whole', 'one', undefined], 1)).toBe('one');
    expect(captured(['whole', 'one', undefined], 2)).toBe('');
    expect(captured(['whole'], 5)).toBe('');
  });

  it('looks a key up in a map with a fallback', () => {
    const map = new Map([['a', 1]]);

    expect(lookup(map, 'a', 0)).toBe(1);
    expect(lookup(map, 'b', 0)).toBe(0);
  });
});
