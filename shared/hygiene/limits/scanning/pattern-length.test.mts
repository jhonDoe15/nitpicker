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

  it('gives no length for a pattern whose spaces are ignored', () => {
    expect(patternLength('^(?x)a b$')).toBeUndefined();
  });
});
