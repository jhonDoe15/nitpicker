import { describe, expect, it } from 'vitest';
import { patternLength } from './pattern-length.mts';

const UNBOUNDED = Number.POSITIVE_INFINITY;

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

  it.each([
    String.raw`^(ab)\1$`,
    String.raw`^(?<pair>ab)\k<pair>$`,
    '^(?P<pair>ab)(?P=pair)$',
    String.raw`^((a)\2){3}$`,
    String.raw`^(a)$|^(b)\2$`,
  ])('gives no length to %s, which repeats what a group matched', (pattern) => {
    expect(patternLength(pattern)).toBeUndefined();
  });

  it.each([
    [String.raw`^(?=(\w)\1)\w{5}$`, 5, 5],
    [String.raw`^[\1]{2}$`, 2, 2],
    [String.raw`^\\1$`, 2, 2],
  ])('counts %s, which consumes no back reference, as %i to %i', (pattern, min, max) => {
    expect(patternLength(pattern)).toEqual({ min, max });
  });

  it.each([
    ['^a{,3}$', 0, 3],
    ['^a{,3}?b$', 1, 4],
    ['^a{,}$', 0, UNBOUNDED],
    [String.raw`^a\{,3}$`, 5, 5],
    ['^[{,3}]$', 1, 1],
  ])('counts the Python pattern %s as %i to %i characters', (pattern, min, max) => {
    expect(patternLength(pattern, { python: true })).toEqual({ min, max });
  });

  it('reads {,3} as literal text outside Python', () => {
    expect(patternLength('^a{,3}$')).toEqual({ min: 5, max: 5 });
  });

  it('gives no length for a pattern whose spaces are ignored', () => {
    expect(patternLength('^(?x)a b$')).toBeUndefined();
  });
});

describe('the lengths a regular expression admits', () => {
  it.each([
    ['^a{3}$', 3, 3],
    ['^a{2,}$', 2, UNBOUNDED],
    ['^a{2,5}?$', 2, 5],
    ['^a*b+c?$', 1, UNBOUNDED],
    ['^(ab|c){2}$', 2, 4],
    ['^(?=abc)x(?<!q)$', 1, 1],
    ['^(?:ab)(?<tail>c)$', 3, 3],
    ['^[a-z\\]]{4}\\b\\.$', 5, 5],
    ['\\Aab\\Z', 2, 2],
    ['^ab)c$', 3, 3],
    ['^((ab$', 2, 2],
  ])('reads %s', (pattern, min, max) => {
    expect(patternLength(pattern)).toStrictEqual({ min, max });
  });

  it.each(['ab', '^ab', 'ab$', '^ab\\$'])('gives no range to the unanchored %s', (pattern) => {
    expect(patternLength(pattern)).toBeUndefined();
  });

  it('anchors a pattern that the framework matches as a whole', () => {
    expect(patternLength('ab|c', { implicitAnchors: true })).toStrictEqual({ min: 1, max: 2 });
  });
});

describe('the length of an empty pattern', () => {
  it('is unknown, because no branch is anchored', () => {
    expect(patternLength('')).toBeUndefined();
  });
});
