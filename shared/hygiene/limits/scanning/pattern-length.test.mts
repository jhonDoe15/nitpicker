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
