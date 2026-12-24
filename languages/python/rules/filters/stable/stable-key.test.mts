import { describe, expect, it } from 'vitest';
import { derivesStableKey } from './stable-key.mts';

const linesOf = (source: readonly string[]) => (line: number) => source[line - 1];

describe('a weak hash that derives a stable key', () => {
  it.each([
    [
      'a one line function on the first line that feeds a UUID',
      ['def f(x): return UUID(md5(x).hexdigest())'],
      { line: 1, column: 23 },
      true,
    ],
    [
      'a function without a stable name when the column is unknown',
      ['def f(x):', '    return UUID(md5(x).hexdigest())'],
      { line: 2 },
      false,
    ],
    [
      'a line past the end of the file',
      ['def cache_key(x):', '    return md5(x).hexdigest()'],
      { line: 9, column: 1 },
      false,
    ],
  ])('judges %s', (_name, source, site, stable) => {
    expect(derivesStableKey(linesOf(source), site)).toBe(stable);
  });
});
