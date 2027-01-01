import { existsSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fixtureGit, useGitFixtures } from '../diff/git/test-support/git-repository.mts';
import { stagedCapture } from './capture-index.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();
const NO_FILE_NAME = 'index\0';

describe('the staged run of an index git cannot be started with', () => {
  const run = (indexFile: string | undefined) => {
    const { root } = createGitRepository({ 'a.txt': 'a\n' });
    const staged = { options: { staged: true }, indexFile, stderr: { write: () => true } };
    return { root, capture: stagedCapture(staged, root) };
  };

  it('fails with the error of the process when the staged configuration is compared', () => {
    expect(() => run(NO_FILE_NAME)).toThrow('without null bytes');
  });

  it('says so when the repository is gone by the time the index is read', () => {
    const { root, capture } = run(undefined);

    expect(() => capture?.(`${root}-gone`, 'HEAD')).toThrow(
      expect.objectContaining({ code: 'ENOENT' }),
    );
  });

  it('wraps corrupt and non-file index paths as unreadable staged changes', () => {
    const { root, baseSha } = createGitRepository({ 'a.txt': 'a\n' });
    const corruptIndex = path.join(temporaryRoot('nitpicker-corrupt-index-'), 'index');
    writeFileSync(corruptIndex, 'not an index');
    const unreadable = stagedCapture(
      { options: { staged: true }, indexFile: corruptIndex, stderr: { write: () => true } },
      root,
    );
    const nonDirectoryIndex = stagedCapture(
      {
        options: { staged: true },
        indexFile: path.join(root, 'a.txt', 'index'),
        stderr: { write: () => true },
      },
      root,
    );

    const recoveryAdvice =
      'Resolve the conflicts and stage the files, or run nitpicker without --staged\\.$';

    expect(() => unreadable?.(root, baseSha)).toThrow(
      new RegExp(`^Cannot read the staged changes: .+${recoveryAdvice}`, 'su'),
    );
    expect(() => nonDirectoryIndex?.(root, baseSha)).toThrow(
      new RegExp(
        `^Cannot read the staged changes: Cannot copy git index .+${recoveryAdvice}`,
        'su',
      ),
    );
  });
});

describe('stagedCapture without locking the index', () => {
  it('captures staged changes while the repository index lock is held', () => {
    const { root, baseSha } = createGitRepository({ 'a.txt': 'a\n' });
    writeFileSync(path.join(root, 'a.txt'), 'staged\n');
    fixtureGit(root, ['add', '--', 'a.txt']);
    const lockPath = path.join(root, '.git', 'index.lock');
    writeFileSync(lockPath, '');

    const capture = stagedCapture(
      { options: { staged: true }, indexFile: undefined, stderr: { write: () => true } },
      root,
    );
    const capturedSha = String(capture?.(root, baseSha));

    expect(fixtureGit(root, ['show', `${capturedSha}:a.txt`])).toBe('staged\n');
    expect(existsSync(lockPath)).toBe(true);
  });

  it('captures a custom index file while its lock is held', () => {
    const { root, baseSha } = createGitRepository({ 'a.txt': 'a\n' });
    writeFileSync(path.join(root, 'a.txt'), 'hook-staged\n');
    const indexFile = path.join(temporaryRoot('nitpicker-hook-index-'), 'index');
    fixtureGit(root, ['read-tree', 'HEAD'], { indexFile });
    fixtureGit(root, ['add', '--', 'a.txt'], { indexFile });
    const lockPath = `${indexFile}.lock`;
    writeFileSync(lockPath, '');

    const capture = stagedCapture(
      { options: { staged: true }, indexFile, stderr: { write: () => true } },
      root,
    );
    const capturedSha = String(capture?.(root, baseSha));

    expect(fixtureGit(root, ['show', `${capturedSha}:a.txt`])).toBe('hook-staged\n');
    expect(existsSync(lockPath)).toBe(true);
  });

  it('writes an empty tree without creating a missing custom index file', () => {
    const { root, baseSha } = createGitRepository({ 'a.txt': 'a\n' });
    const indexFile = path.join(temporaryRoot('nitpicker-missing-index-'), 'index');

    const capture = stagedCapture(
      { options: { staged: true }, indexFile, stderr: { write: () => true } },
      root,
    );
    const capturedSha = String(capture?.(root, baseSha));

    expect(fixtureGit(root, ['ls-tree', '-r', '--name-only', capturedSha]).trim()).toBe('');
    expect(existsSync(indexFile)).toBe(false);
  });

  it('leaves split-index shared files untouched in the repository', () => {
    const files = Object.fromEntries(
      Array.from({ length: 10 }, (_, index) => [`f${String(index)}.txt`, `v0-${String(index)}\n`]),
    );
    const { root, baseSha } = createGitRepository(files);
    fixtureGit(root, ['config', 'core.splitIndex', 'true']);
    fixtureGit(root, ['update-index', '--split-index']);
    writeFileSync(path.join(root, 'f0.txt'), 'staged\n');
    fixtureGit(root, ['add', '--', 'f0.txt']);
    fixtureGit(root, ['config', 'splitIndex.maxPercentChange', '0']);
    fixtureGit(root, ['config', 'splitIndex.sharedIndexExpire', 'now']);
    const sharedBefore = readdirSync(path.join(root, '.git')).filter((name) =>
      name.startsWith('sharedindex.'),
    );

    const capture = stagedCapture(
      { options: { staged: true }, indexFile: undefined, stderr: { write: () => true } },
      root,
    );
    const capturedSha = String(capture?.(root, baseSha));

    expect(fixtureGit(root, ['show', `${capturedSha}:f0.txt`])).toBe('staged\n');
    expect(
      readdirSync(path.join(root, '.git')).filter((name) => name.startsWith('sharedindex.')),
    ).toEqual(sharedBefore);
    expect(fixtureGit(root, ['status', '--short'])).toBe('M  f0.txt\n');
  });
});
