import { describe, expect, it } from 'vitest';
import { classExpander } from './class-globs.mts';
import { globMatcher } from '../glob.mts';

const NAMES = ['lib-a', 'lib-b', 'lib-3', 'lib-]', 'lib-,', 'lib-/', 'lib--', 'lib-😁'];

function matching(glob: string): string[] {
  const matcher = globMatcher(classExpander(NAMES)(glob));
  return NAMES.filter((name) => matcher.test(name));
}

describe('a character class in a workspace glob', () => {
  it.each([
    ['lib-[ab]', ['lib-a', 'lib-b']],
    ['lib-[0-9b]', ['lib-b', 'lib-3']],
    ['lib-[!ab]', ['lib-3', 'lib-]', 'lib-,', 'lib--', 'lib-😁']],
    ['lib-[^0-9a-z]', ['lib-]', 'lib-,', 'lib--', 'lib-😁']],
    ['lib-[😀-😂]', ['lib-😁']],
    ['lib-[]a]', ['lib-a', 'lib-]']],
    ['lib-[a-]', ['lib-a', 'lib--']],
    ['lib-[xyz]', []],
    ['lib-a', ['lib-a']],
  ])('%s matches %j', (glob, expected) => {
    expect(matching(glob)).toEqual(expected);
  });
});
