import { describe, expect, it } from 'vitest';
import { patternLength } from './pattern-length.mts';

describe('the length a pattern allows', () => {
  it.each([
    [String.raw`^\p{L}{1,50}$`, 1, 50],
    [String.raw`^\pL{2}$`, 2, 2],
    [String.raw`^\x41{3}$`, 3, 3],
    [String.raw`^\x{1F600}$`, 1, 1],
    [String.raw`^\u0041\cJ\012$`, 3, 3],
    [String.raw`^(?i)ab$`, 2, 2],
    [String.raw`^(?i:ab){2}$`, 4, 4],
    [String.raw`^a\.\d{2}$`, 4, 4],
    [String.raw`^\U0001F600$`, 1, 1],
    [String.raw`^\0477$`, 2, 2],
    [String.raw`^\p{3}$`, 3, 3],
    [String.raw`^(?a)ab$`, 2, 2],
  ])('counts %s as %i to %i characters', (pattern, min, max) => {
    expect(patternLength(pattern)).toEqual({ min, max });
  });

  it.each(['^a|b$', '^ab|cde$', '^a$|b', 'a|^b$', String.raw`^a|[|]b$`])(
    'gives no length when a search can match %s by one unanchored branch',
    (pattern) => {
      expect(patternLength(pattern)).toBeUndefined();
    },
  );

  it.each([
    ['^a$|^bcd$', 1, 3],
    [String.raw`\Aab\z|^c$`, 1, 2],
    ['^(a|bc)$', 1, 2],
    ['^[|]$', 1, 1],
    [String.raw`^a\|b$`, 3, 3],
  ])('counts %s, anchored on every branch, as %i to %i characters', (pattern, min, max) => {
    expect(patternLength(pattern)).toEqual({ min, max });
  });

  it('reads an end anchor that follows an escaped backslash', () => {
    expect(patternLength(String.raw`^C:\\$|^/$`)).toEqual({ min: 1, max: 3 });
  });

  it.each([String.raw`^a\$`, String.raw`^a\\z`, String.raw`^a\$|^b$`])(
    'reads the escaped end of %s as a character, not as an anchor',
    (pattern) => {
      expect(patternLength(pattern)).toBeUndefined();
    },
  );

  it('anchors both ends of every branch where the whole value must match', () => {
    expect(patternLength('a|bcd', { implicitAnchors: true })).toEqual({ min: 1, max: 3 });
  });

  it('gives no length for a pattern whose spaces are ignored', () => {
    expect(patternLength('^(?x)a b$')).toBeUndefined();
  });
});
