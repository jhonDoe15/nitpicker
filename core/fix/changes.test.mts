import { rmSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { commit, fixtureGit, useGitFixtures } from '../diff/git/test-support/git-repository.mts';
import { writeFiles } from '../diff/git/test-support/fixture-files.mts';
import { collectWorkingTreeChanges, parseNameStatus, readBaseFiles } from './changes.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();

const FILE = { path: 'a', baseRepositoryPath: 'a' };

function batchEnding(result: { readonly status: number | null; readonly stderr: string }) {
  return () => ({
    pid: 1,
    output: [],
    signal: null,
    status: result.status,
    stdout: Buffer.alloc(0),
    stderr: Buffer.from(result.stderr),
  });
}

function reading(spawn?: ReturnType<typeof batchEnding>, repositoryRoot = '.') {
  return () =>
    readBaseFiles({
      repositoryRoot,
      mergeBaseSha: 'HEAD',
      files: [FILE],
      ...(spawn === undefined ? {} : { spawn }),
    });
}

describe('readBaseFiles', () => {
  it('refuses a base path with a newline before it asks git', () => {
    expect(() =>
      readBaseFiles({
        repositoryRoot: '.',
        mergeBaseSha: 'HEAD',
        files: [{ path: 'a', baseRepositoryPath: 'a\nb' }],
      }),
    ).toThrow('Cannot read a base path containing a newline: a\nb');
  });
  it('fails when git cannot start', () => {
    const missing = path.join(temporaryRoot('nitpicker-changes-'), 'gone');

    expect(reading(undefined, missing)).toThrow('ENOENT');
  });
  it.each([
    [{ status: 128, stderr: 'fatal: broken\n' }, 'git cat-file --batch failed: fatal: broken'],
    [{ status: 3, stderr: '' }, 'git cat-file --batch failed: exit status 3'],
  ])('reports git ending with %o', (result, message) => {
    expect(reading(batchEnding(result))).toThrow(message);
  });
});

describe('parseNameStatus', () => {
  it.each([
    ['M\0', 'Malformed git status output for M: missing path'],
    ['R100\0a\0\0', 'Malformed git status output for R100: missing destination'],
  ])('refuses the cut off output %j', (output, message) => {
    expect(() => parseNameStatus(output)).toThrow(message);
  });
});

describe('collectWorkingTreeChanges in a project folder', () => {
  it('merges the committed, staged and unstaged changes of one file', () => {
    const { root } = createGitRepository(
      { 'app/b.txt': 'first file\n', 'app/c.txt': 'other content\n', 'app/m.txt': 'm\n' },
      { baseRef: 'base' },
    );
    fixtureGit(root, ['checkout', '-q', '-b', 'topic']);
    rmSync(path.join(root, 'app/b.txt'));
    writeFiles(root, { 'app/m.txt': 'committed\n' });
    commit(root, 'delete and edit');
    fixtureGit(root, ['mv', 'app/c.txt', 'app/b.txt']);
    writeFiles(root, { 'app/m.txt': 'unstaged\n' });

    const { changes } = collectWorkingTreeChanges({
      repositoryRoot: root,
      projectRoot: path.join(root, 'app'),
      baseRef: 'base',
    });

    expect(
      changes.map(({ path: name, basePath, sources, previousRepositoryPaths }) => ({
        name,
        basePath,
        sources,
        previousRepositoryPaths,
      })),
    ).toEqual([
      {
        name: 'b.txt',
        basePath: 'b.txt',
        sources: ['committed', 'staged'],
        previousRepositoryPaths: ['app/c.txt'],
      },
      {
        name: 'm.txt',
        basePath: 'm.txt',
        sources: ['committed', 'unstaged'],
        previousRepositoryPaths: [],
      },
    ]);
  });

  it('reads a project folder whose name is a Git pattern as that folder alone', () => {
    const { root } = createGitRepository(
      { 'app[1]/a.txt': 'a\n', app1: 'b\n' },
      { baseRef: 'base' },
    );
    fixtureGit(root, ['checkout', '-q', '-b', 'topic']);
    writeFiles(root, { 'app[1]/a.txt': 'committed\n', app1: 'committed\n' });
    commit(root, 'edit both');
    writeFiles(root, { 'app[1]/new.txt': 'new\n' });

    const { changes } = collectWorkingTreeChanges({
      repositoryRoot: root,
      projectRoot: path.join(root, 'app[1]'),
      baseRef: 'base',
    });

    expect(changes.map(({ repositoryPath }) => repositoryPath)).toEqual([
      'app[1]/a.txt',
      'app[1]/new.txt',
    ]);
  });
});
