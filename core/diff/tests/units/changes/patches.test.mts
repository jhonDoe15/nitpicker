import { describe, expect, it } from 'vitest';
import { parseChangedLines } from '../../../git/patches/changed-lines.mts';
import { directoryMoves, mapDirectory, scopeTouched } from '../../../git/patches/renames.mts';
import { relativeToProject } from '../../../git/paths.mts';
import { alignHunks, lineMapOf } from '../../../git/unchanged-lines.mts';
import { detachLocalGitVariables } from '../../../git/environment/local-variables.mts';

describe('moved directories', () => {
  it('takes the first name among equally voted destinations', () => {
    const moves = directoryMoves([
      ['a/x.ts', 'c/x.ts'],
      ['a/y.ts', 'b/y.ts'],
    ]);

    expect(moves.get('a')).toBe('b');
  });

  it('moves a folder under a moved one with it', () => {
    expect(mapDirectory('a/sub', new Map([['a', 'b']]))).toBe('b/sub');
  });

  it('keeps every touched path for a project at the repository root', () => {
    expect(scopeTouched(['a.ts'], { baseProjectPath: '.', headProjectPath: '.' })).toStrictEqual(
      new Set(['a.ts']),
    );
  });

  it('refuses a path outside the project', () => {
    expect(() => relativeToProject('other/a.ts', 'app')).toThrow(
      new Error('Git returned path outside project root: other/a.ts'),
    );
  });
});

describe('a diff read into changed lines', () => {
  it('reads a quoted path and skips a hunk header it cannot read', () => {
    const diff = [
      'diff --git "a/a b.ts" "b/a b.ts"',
      '+++ "b/a b.ts"',
      '@@ broken @@',
      '@@ -1 +1 @@',
      '-a',
      '+b',
    ].join('\n');

    const file = parseChangedLines(diff).get('a b.ts');

    expect(file?.ranges).toStrictEqual([[1, 1]]);
    expect(file?.hunks).toStrictEqual([[1, 1, 1, 1]]);
  });
});

describe('lines compared across a change', () => {
  it('aligns nothing without both sources', () => {
    const hunk = { start: 1, count: 1, lines: ['x'] };

    expect(
      alignHunks([{ base: hunk, head: hunk, complete: true }], 'a.py', {
        base: undefined,
        head: 'x',
      }),
    ).toBeUndefined();
  });

  it('finds the same text on a line it has already read and none past the end', () => {
    const map = lineMapOf({ path: 'a.py', sources: { base: 'x = 1', head: 'x = 1' } });

    expect(map.hasSameText({ line: 1 }, { line: 1 })).toBe(true);
    expect(map.hasSameText({ line: 1 }, { line: 1 })).toBe(true);
    expect(map.hasSameText({ line: 9 }, { line: 1 })).toBe(false);
  });
});

describe('git variables of an enclosing repository', () => {
  it('detaches nothing when git cannot be run', () => {
    const environment = { PATH: '', GIT_DIR: 'x' };

    expect(detachLocalGitVariables(environment)).toStrictEqual({});
    expect(environment.GIT_DIR).toBe('x');
  });
});
