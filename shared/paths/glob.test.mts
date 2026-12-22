import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { containedPath, insideFolder } from './contained-path.mts';
import { globMatcher, globToRegExpSource, literalPrefix } from './glob.mts';

const CASES = [
  {
    glob: '**/*.test.{ts,tsx}',
    matching: ['a/b.test.ts', 'b.test.tsx'],
    other: ['a/b.test.js', 'a/btest.ts'],
  },
  {
    glob: 'src/**/shared',
    matching: ['src/shared', 'src/a/b/shared'],
    other: ['src/shared/x', 'lib/shared'],
  },
  { glob: 'src/**', matching: ['src/a', 'src/a/b'], other: ['srcx/a', 'lib/src/a'] },
  { glob: 'a/*/c', matching: ['a/b/c'], other: ['a/b/x/c', 'a/c'] },
  { glob: 'a?c', matching: ['abc'], other: ['a/c', 'ac'] },
  { glob: '{a,{b,c}}/x', matching: ['a/x', 'c/x'], other: ['d/x'] },
  { glob: 'a}b,c', matching: ['a}b,c'], other: ['ab'] },
  { glob: 'src/app/[id]/**', matching: ['src/app/[id]/page.tsx'], other: ['src/app/i/page.tsx'] },
  { glob: '$x.(1)', matching: ['$x.(1)'], other: ['ax.(1)'] },
  {
    glob: String.raw`src/app/\[id\]/*.tsx`,
    matching: ['src/app/[id]/page.tsx'],
    other: ['src/app/i/page.tsx'],
  },
  { glob: String.raw`a\*b\{c\,d\}`, matching: ['a*b{c,d}'], other: ['axb{c,d}', 'a*bc'] },
  {
    glob: 'tests/**/*legacy*',
    matching: ['tests/legacy.ts', 'tests/unit/old-legacy.test.ts'],
    other: ['tests/current.ts', 'src/legacy.ts'],
  },
  {
    glob: 'src/**/legacy.ts',
    matching: ['src/legacy.ts', 'src/a/b/legacy.ts'],
    other: ['src/current.ts', 'src/legacy.tsx', 'other/src/legacy.ts'],
  },
  {
    glob: 'src/**/test/**/legacy.{ts,js}',
    matching: ['src/test/legacy.ts', 'src/a/test/b/legacy.js'],
    other: ['src/test/legacy.tsx', 'src/a/legacy.ts'],
  },
];

describe('globMatcher', () => {
  it('compiles each glob once', () => {
    expect(globMatcher('src/**/*.ts')).toBe(globMatcher('src/**/*.ts'));
  });

  it.each(CASES)(
    'matches $glob like its regular expression source',
    ({ glob, matching, other }) => {
      const pattern = new RegExp(globToRegExpSource(glob));
      const matcher = globMatcher(glob);
      const paths = matching.concat(other);

      expect(paths.map((path) => matcher.test(path))).toEqual(
        paths.map((path) => pattern.test(path)),
      );
      expect(matching.map((path) => matcher.test(path))).toEqual(matching.map(() => true));
      expect(other.map((path) => matcher.test(path))).toEqual(other.map(() => false));
    },
  );

  it('is linear in the path however many ** segments the glob has', () => {
    const glob = `${Array.from({ length: 10 }, () => '**/d').join('/')}/x`;
    const path = `${'d/'.repeat(30)}y`;
    const started = performance.now();

    expect(globMatcher(glob).test(path)).toBe(false);
    expect(performance.now() - started).toBeLessThan(1000);
  });

  it('fails on a brace that is never closed', () => {
    expect(() => globMatcher('src/{a,b')).toThrow(
      new SyntaxError('Invalid glob "src/{a,b": a "{" is never closed'),
    );
  });
});

describe('containedPath', () => {
  const root = path.resolve('project-root');
  const outside = (relative: string) => `${relative} is outside the project`;

  it('resolves a name under the root', () => {
    expect(containedPath(root, 'src/a.py', { outside })).toBe(path.join(root, 'src', 'a.py'));
  });

  it('refuses a name that leaves the root and the root itself by default', () => {
    expect(() => containedPath(root, '../a.py', { outside })).toThrow(
      '../a.py is outside the project',
    );
    expect(() => containedPath(root, '.', { outside })).toThrow('. is outside the project');
  });

  it('allows the root itself when asked', () => {
    expect(containedPath(root, '.', { outside, includeRoot: true })).toBe(root);
    expect(() => containedPath(root, '..', { outside, includeRoot: true })).toThrow(
      '.. is outside the project',
    );
  });
});

describe('literal glob prefixes', () => {
  it('stops at the first character with a glob meaning', () => {
    expect(literalPrefix('/repo/src/index.ts')).toBe('/repo/src/index.ts');
    expect(literalPrefix('/repo/src/**/*.ts')).toBe('/repo/src/');
    expect(literalPrefix('/repo/a?b')).toBe('/repo/a');
    expect(literalPrefix('/repo/{a,b}/x')).toBe('/repo/');
    expect(literalPrefix('/repo/a\\*b')).toBe('/repo/a');
    expect(literalPrefix('/repo/a,b')).toBe('/repo/a');
    expect(literalPrefix('*.ts')).toBe('');
  });

  it('is the start of every value the glob matches', () => {
    const globs = ['/r/src/**/*.ts', '/r/{a,b}/c', '/r/x?y/z', '/r/a\\*b', 'lib/*', '/r/plain.ts'];
    const values = [
      '/r/src/a/b.ts',
      '/r/a/c',
      '/r/b/c',
      '/r/xzy/z',
      '/r/a*b',
      'lib/x',
      '/r/plain.ts',
    ];
    const misses = globs.flatMap((glob) =>
      values
        .filter((value) => globMatcher(glob).test(value) && !value.startsWith(literalPrefix(glob)))
        .map((value) => [glob, value]),
    );

    expect(misses).toEqual([]);
    expect(values.every((value) => globs.some((glob) => globMatcher(glob).test(value)))).toBe(true);
  });
});

describe('insideFolder', () => {
  it('resolves a name under the folder and names the file and folder when it leaves it', () => {
    expect(insideFolder('project-root', 'a.txt', 'The report')).toBe(
      path.resolve('project-root', 'a.txt'),
    );
    expect(() => insideFolder('project-root', '../a.txt', 'The report')).toThrow(
      'The report ../a.txt is outside project-root',
    );
  });
});
