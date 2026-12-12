import { describe, expect, it } from 'vitest';
import { globProblem } from './glob-problems.mts';

const UNCLOSED = 'a "{" is never closed';

describe('globProblem', () => {
  it.each(['{a,b', 'src/{a,{b,c}', '{', 'a{b/c{d}'])('reports an unclosed brace in %s', (glob) => {
    expect(globProblem(glob)).toBe(UNCLOSED);
  });

  it.each(['{a,b}', 'src/{a,{b,c}}', 'a\\{b', '\\{{a}', 'a}', '}{a}', '*.mts'])(
    'accepts balanced, escaped or stray closing braces in %s',
    (glob) => {
      expect(globProblem(glob)).toBeUndefined();
    },
  );

  it('keeps counting after an escaped brace', () => {
    expect(globProblem('\\{{a')).toBe(UNCLOSED);
  });

  it('reports a leading dot slash, a trailing slash and regular expression flags', () => {
    expect(globProblem('./src/*.mts')).toBe(
      'drop the leading "./": globs match from the project root',
    );
    expect(globProblem('src/')).toBe('drop the trailing "/": write {fix}');
    expect(globProblem('(?i)readme.md')).toBe(
      'regular expression flags such as (?i) are not supported: globs match case-sensitively, so list each spelling in braces, such as {README,readme}.md',
    );
  });
});
