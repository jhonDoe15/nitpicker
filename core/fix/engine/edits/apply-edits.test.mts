import { chmodSync, existsSync, readFileSync, statSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../diff/git/test-support/fixture-files.mts';
import { applyFixes } from '../../test-support/engine-views.mts';
import { holds, removed, replaced } from './file-records.mts';
import { checkRealPath } from './real-paths.mts';
import { snapshotOf, createSnapshot } from './snapshot.mts';
import type { WholeEdit } from '../../typed/edit-types.mts';
import type { Edit } from '../../test-support/engine-views.mts';

const { temporaryRoot } = useGitFixtures();

function project(files: Readonly<Record<string, string>>) {
  const root = temporaryRoot('nitpicker-apply-edits-');
  writeFiles(root, files);
  return { root, snapshot: createSnapshot(root, Object.keys(files)) };
}

function entry(...edits: readonly Edit[]) {
  return {
    recipe: 'demo',
    fix: { finding: { tool: 'demo', rule: 'x', path: 'a.txt', line: 1 }, edits },
  };
}

function read(root: string, name: string) {
  return readFileSync(path.join(root, name), 'utf8');
}

describe('applyFixes', () => {
  it('composes the range edits of several fixes on one file and keeps its mode', () => {
    const { root, snapshot } = project({ 'a.txt': 'one two three' });
    chmodSync(path.join(root, 'a.txt'), 0o755);
    const fixes = [
      entry({ type: 'replace', path: 'a.txt', start: 8, end: 13, text: '3' }),
      entry({ type: 'replace', path: 'a.txt', start: 0, end: 3, text: '1' }),
      entry({ type: 'replace', path: 'a.txt', start: 4, end: 4, text: '+' }),
    ];

    const result = applyFixes(root, snapshot, fixes);

    expect(read(root, 'a.txt')).toBe('1 +two 3');
    expect(statSync(path.join(root, 'a.txt')).mode & 0o777).toBe(0o755);
    expect(result).toEqual({ applied: fixes, changedMeanwhile: [], errors: [] });
  });
  it('drops every fix on a file that changed after the snapshot', () => {
    const { root, snapshot } = project({ 'a.txt': 'old', 'b.txt': 'b' });
    writeFileSync(path.join(root, 'a.txt'), 'edited');
    const both = entry(
      { type: 'replace', path: 'a.txt', start: 0, end: 3, text: 'new' },
      { type: 'replace', path: 'b.txt', start: 0, end: 1, text: 'B' },
    );

    const result = applyFixes(root, snapshot, [both]);

    expect([read(root, 'a.txt'), read(root, 'b.txt')]).toEqual(['edited', 'b']);
    expect(result).toEqual({ applied: [], changedMeanwhile: ['a.txt'], errors: [] });
  });
  it('does not replace a file that appeared where a fix creates or moves one', () => {
    const { root, snapshot } = project({ 'a.txt': 'a' });
    writeFiles(root, { 'new.txt': 'theirs', 'to.txt': 'theirs' });

    const result = applyFixes(root, snapshot, [
      entry({ type: 'write', path: 'new.txt', text: 'ours' }),
      entry({ type: 'move', from: 'a.txt', to: 'to.txt' }),
    ]);

    expect([read(root, 'new.txt'), read(root, 'to.txt'), read(root, 'a.txt')]).toEqual([
      'theirs',
      'theirs',
      'a',
    ]);
    expect(result).toEqual({ applied: [], changedMeanwhile: ['a.txt', 'new.txt'], errors: [] });
  });
  it('moves and deletes files that still hold the snapshot bytes', () => {
    const { root, snapshot } = project({ 'a.txt': 'a', 'b.txt': 'b' });

    applyFixes(root, snapshot, [
      entry({ type: 'move', from: 'a.txt', to: 'dir/a.txt' }),
      entry({ type: 'delete', path: 'b.txt' }),
    ]);

    expect([existsSync(path.join(root, 'a.txt')), existsSync(path.join(root, 'b.txt'))]).toEqual([
      false,
      false,
    ]);
    expect(read(root, 'dir/a.txt')).toBe('a');
  });
  it('undoes every write of a fix when one of its paths fails, and reports the failure', () => {
    const { root, snapshot } = project({ 'a.txt': 'aa', blocker: 'file' });
    const fix = entry(
      { type: 'replace', path: 'a.txt', start: 0, end: 1, text: 'Z' },
      { type: 'write', path: 'blocker/n.txt', text: 'n' },
    );
    const other = entry({ type: 'replace', path: 'a.txt', start: 1, end: 2, text: 'Y' });

    const result = applyFixes(root, snapshot, [fix, other]);

    expect(read(root, 'a.txt')).toBe('aa');
    expect(result).toEqual({
      applied: [],
      changedMeanwhile: [],
      errors: [`blocker/n.txt: blocker/n.txt is inside blocker, which is not a folder`],
    });
  });
});

describe('the file records under an edit', () => {
  it('holds no missing or unexpected file, and says why a folder cannot be read', () => {
    const { root } = project({ 'a.txt': 'a' });
    const file = path.join(root, 'a.txt');

    expect([
      holds(file, Buffer.from('a')),
      holds(file, undefined),
      holds(path.join(root, 'gone'), Buffer.from('a')),
    ]).toEqual([true, false, false]);
    expect(() => holds(root, Buffer.from('a'))).toThrow('EISDIR');
  });

  it('moves nothing onto a file that exists, or from a file that changed', () => {
    const { root } = project({ 'a.txt': 'a', 'b.txt': 'b' });
    const move: Extract<WholeEdit, { type: 'move' }> = { type: 'move', from: 'a.txt', to: 'b.txt' };
    const source = { projectRoot: root, file: path.join(root, 'a.txt') };

    expect(removed({ ...source, expected: Buffer.from('other') }, move)).toBeUndefined();
    expect(() => removed({ ...source, expected: Buffer.from('a') }, move)).toThrow('EEXIST');
    expect([read(root, 'a.txt'), read(root, 'b.txt')]).toEqual(['a', 'b']);
  });

  it('writes nothing for a replaced text nobody read or that changed since', () => {
    const { root } = project({ 'a.txt': 'now' });
    const file = path.join(root, 'a.txt');

    expect([
      replaced(file, undefined, 'new'),
      replaced(file, Buffer.from('before'), 'new'),
    ]).toEqual([undefined, undefined]);
    expect(read(root, 'a.txt')).toBe('now');
  });

  it('copies a moved file where the file system refuses a hard link', () => {
    const { root } = project({ 'a.txt': 'a' });
    const source = {
      projectRoot: root,
      file: path.join(root, 'a.txt'),
      expected: Buffer.from('a'),
    };

    const record = removed(
      {
        ...source,
        link: () => {
          throw Object.assign(new Error('no hard links'), { code: 'EPERM' });
        },
      },
      { type: 'move', from: 'a.txt', to: 'b.txt' },
    );
    record?.commit();

    expect([existsSync(source.file), read(root, 'b.txt')]).toEqual([false, 'a']);
  });

  it('refuses a symbolic link and passes on a name the file system cannot look up', () => {
    const { root } = project({ 'a.txt': 'a' });
    symlinkSync(path.join(root, 'a.txt'), path.join(root, 'link.txt'));

    expect(() => checkRealPath(root, 'link.txt')).toThrow('link.txt is a symbolic link');
    expect(() => checkRealPath(root, 'x'.repeat(300))).toThrow('ENAMETOOLONG');
  });

  it('snapshots a name without bytes as read but absent', () => {
    const snapshot = snapshotOf(new Map([['gone.txt', undefined]]));

    expect([snapshot.files, snapshot.read('gone.txt'), snapshot.isRead('gone.txt')]).toEqual([
      [],
      undefined,
      true,
    ]);
  });
});
