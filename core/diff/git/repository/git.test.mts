import { spawnSync } from 'node:child_process';
import { existsSync, readdirSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { commit, fixtureGit, useGitFixtures } from '../test-support/git-repository.mts';
import { IndexCopyError, captureWorkingTree, resolveComparison, withCopiedIndex } from './git.mts';
import { commitOf, resolveBase } from './base-ref.mts';
import { GitCommandError } from './command.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();

const SECOND = Date.UTC(2026, 0, 1) / 1000;

describe('a repository folder git cannot start in', () => {
  it('fails instead of reading as a missing commit', () => {
    const folder = path.join(createGitRepository().root, 'missing');

    expect(() => commitOf(folder, 'HEAD')).toThrow('ENOENT');
  });
});

describe('captureWorkingTree', () => {
  it.each([
    ['at the start of', 0],
    ['at the very end of', 0.9996],
  ])(
    'captures a same-size edit when the index was written %s that second',
    (_moment, indexOffset) => {
      const repository = createGitRepository();
      fixtureGit(repository.root, ['config', 'core.checkStat', 'minimal']);
      const filePath = path.join(repository.root, 'a.txt');
      writeFileSync(filePath, 'old\n');
      utimesSync(filePath, SECOND, SECOND);
      commit(repository.root, 'add a');
      const headSha = fixtureGit(repository.root, ['rev-parse', 'HEAD']).trim();
      const indexTime = SECOND + indexOffset;
      utimesSync(path.join(repository.root, '.git', 'index'), indexTime, indexTime);
      writeFileSync(filePath, 'new\n');
      utimesSync(filePath, SECOND, SECOND);

      const capturedSha = captureWorkingTree(repository.root, headSha);

      expect(fixtureGit(repository.root, ['show', `${capturedSha}:a.txt`])).toBe('new\n');
    },
  );

  it('produces the same commit SHA for an unchanged dirty working tree', () => {
    const repository = createGitRepository({ 'a.txt': 'old\n' });
    const headSha = fixtureGit(repository.root, ['rev-parse', 'HEAD']).trim();
    writeFileSync(path.join(repository.root, 'a.txt'), 'dirty\n');

    const first = captureWorkingTree(repository.root, headSha);
    const second = captureWorkingTree(repository.root, headSha);

    expect(first).not.toBe(headSha);
    expect(second).toBe(first);
  });

  it('leaves split-index shared files untouched in the repository', () => {
    const files = Object.fromEntries(
      Array.from({ length: 10 }, (_, index) => [`f${String(index)}.txt`, `v0-${String(index)}\n`]),
    );
    const repository = createGitRepository(files);
    fixtureGit(repository.root, ['config', 'core.splitIndex', 'true']);
    fixtureGit(repository.root, ['update-index', '--split-index']);
    fixtureGit(repository.root, ['config', 'splitIndex.maxPercentChange', '0']);
    fixtureGit(repository.root, ['config', 'splitIndex.sharedIndexExpire', 'now']);
    const sharedBefore = readdirSync(path.join(repository.root, '.git')).filter((name) =>
      name.startsWith('sharedindex.'),
    );
    writeFileSync(path.join(repository.root, 'f0.txt'), 'dirty\n');

    const capturedSha = captureWorkingTree(repository.root, repository.baseSha);

    expect(fixtureGit(repository.root, ['show', `${capturedSha}:f0.txt`])).toBe('dirty\n');
    expect(
      readdirSync(path.join(repository.root, '.git')).filter((name) =>
        name.startsWith('sharedindex.'),
      ),
    ).toEqual(sharedBefore);
    expect(fixtureGit(repository.root, ['status', '--short'])).toBe(' M f0.txt\n');
  });
});

describe('withCopiedIndex', () => {
  it('removes its temporary folder and leaves a missing custom index uncreated', () => {
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const missingIndex = path.join(temporaryRoot('nitpicker-missing-index-'), 'index');

    const copyPath = withCopiedIndex(repository.root, missingIndex, (_run, temporaryIndexPath) => {
      expect(existsSync(path.dirname(temporaryIndexPath))).toBe(true);
      expect(existsSync(temporaryIndexPath)).toBe(false);
      return temporaryIndexPath;
    });

    expect(copyPath).not.toBe(missingIndex);
    expect(existsSync(missingIndex)).toBe(false);
    expect(existsSync(path.dirname(copyPath))).toBe(false);
  });

  it('throws IndexCopyError pointing at the source path when copying fails', () => {
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const invalidIndex = path.join(repository.root, 'a.txt', 'index');

    let caught: unknown;
    try {
      withCopiedIndex(repository.root, invalidIndex, () => 'unreachable');
    } catch (error) {
      caught = error;
    }

    expect(caught).toBeInstanceOf(IndexCopyError);
    expect(caught instanceof IndexCopyError ? caught.path : undefined).toBe(invalidIndex);
  });
});

describe('resolveComparison', () => {
  it.each([
    [
      [],
      'develop',
      'The repository has no remote to fetch it from: pass a local branch, tag or commit that HEAD shares history with.',
    ],
    [
      ['gitlab'],
      'develop',
      'No remote is named "origin" (remotes: gitlab). Fetch the branch from one and retry.',
    ],
    [
      ['gitlab', 'github'],
      'origin/develop',
      'No remote is named "origin" (remotes: github, gitlab). Fetch the branch from one and retry.',
    ],
    [
      ['gitlab'],
      'release/1.x',
      'No remote is named "release" or "origin" (remotes: gitlab). Fetch the branch from one and retry.',
    ],
    [['gitlab'], 'gitlab/develop', "Run `git fetch 'gitlab' 'develop'` and retry."],
    [['origin'], 'release/1.x', "Run `git fetch 'origin' 'release/1.x'` and retry."],
  ])('with remotes %j, says how to get a missing %s', (remotes, baseRef, advice) => {
    const repository = createGitRepository();
    for (const remote of remotes) {
      fixtureGit(repository.root, ['remote', 'add', remote, path.join(repository.root, remote)]);
    }

    expect(() => resolveComparison(repository.root, baseRef)).toThrow(
      new Error(`Cannot resolve base ref "${baseRef}". ${advice}`),
    );
  });
});

describe('GitCommandError', () => {
  it('has no exit code for a git command that a signal ended', () => {
    const result = spawnSync('sh', ['-c', 'kill -9 $$'], { encoding: 'utf8', timeout: 10_000 });
    const error = new GitCommandError({ args: ['status'], cwd: '/repository', result });

    expect([error.exitCode, error.message]).toEqual([
      undefined,
      'git status failed in /repository: no diagnostic output',
    ]);
  });
});

describe('the base of a branch that tracks a local branch', () => {
  it('uses the tracked branch, unless that branch is gone', () => {
    const { root } = createGitRepository();
    fixtureGit(root, ['branch', '-q', '-m', 'trunk']);
    fixtureGit(root, ['checkout', '-q', '-b', 'topic', '--track', 'trunk']);
    fixtureGit(root, ['commit', '-q', '--allow-empty', '-m', 'next']);
    const inferred = () => resolveBase({ repositoryRoot: root, environment: {}, staged: false });

    expect(inferred()).toEqual({ baseRef: 'trunk', source: 'upstream' });
    fixtureGit(root, ['branch', '-q', '-D', 'trunk']);
    expect(inferred).toThrow(/^No base found/u);
  });
});
