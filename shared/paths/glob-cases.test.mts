import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { byText } from '../text-order/by-text.mts';
import { globMatcher, globToRegExpSource } from './glob.mts';
import cases from './glob-cases.json' with { type: 'json' };

type Cases = {
  readonly globs: readonly {
    readonly glob: string;
    readonly source: string;
    readonly matching: readonly string[];
    readonly other: readonly string[];
  }[];
  readonly unclosed: readonly {
    readonly glob: string;
    readonly source: string;
    readonly message: string;
  }[];
  readonly short: {
    readonly characters: string;
    readonly longest: number;
    readonly paths: readonly string[];
    readonly digests: Readonly<Record<string, string>>;
  };
  readonly sorted: readonly string[];
};

const CASES: Cases = cases;

function isClosed(glob: string): boolean {
  try {
    globMatcher(glob);
    return true;
  } catch {
    return false;
  }
}

function answer(glob: string, paths: readonly string[]): string {
  if (!isClosed(glob)) {
    return `${glob}\tinvalid\n`;
  }
  const matcher = globMatcher(glob);
  const bits = paths.map((path) => (matcher.test(path) ? '1' : '0')).join('');
  return `${glob}\t${bits}\t${globToRegExpSource(glob)}\n`;
}

function shortGlobs(first: string, characters: readonly string[], longest: number): string[] {
  const lengths = [[first]];
  for (const globs of lengths) {
    if (lengths.length < longest) {
      lengths.push(globs.flatMap((glob) => characters.map((character) => glob + character)));
    }
  }
  return lengths.flat();
}

describe('the globs that the engine reads too', () => {
  it.each(CASES.globs)('matches $glob', ({ glob, source, matching, other }) => {
    const matcher = globMatcher(glob);

    expect(globToRegExpSource(glob)).toBe(source);
    expect(matching.filter((path) => !matcher.test(path))).toEqual([]);
    expect(other.filter((path) => matcher.test(path))).toEqual([]);
  });

  it.each(CASES.unclosed)('refuses $glob', ({ glob, source, message }) => {
    expect(() => globMatcher(glob)).toThrow(message);
    expect(globToRegExpSource(glob)).toBe(source);
  });

  it('reads every short glob the same way', () => {
    const { characters, longest, paths, digests } = CASES.short;
    const alphabet = Array.from(characters);
    const found = alphabet.map((first): [string, string] => {
      const answers = shortGlobs(first, alphabet, longest).map((glob) => answer(glob, paths));
      const digest = createHash('sha256').update(answers.join('')).digest('hex').slice(0, 16);
      return [first, digest];
    });

    expect(Object.fromEntries(found)).toEqual(digests);
  });

  it('sorts text by its code units', () => {
    expect(CASES.sorted.toReversed().toSorted(byText)).toEqual(CASES.sorted);
  });
});
