import {
  chmodSync,
  existsSync,
  mkdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  statSync,
  symlinkSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { temporaryRootMaker } from '../../../test-support/temporary-roots.mts';
import { removeTrackedTemporaryPaths } from '../../../tooling/temporary-files.mts';
import {
  HEAD_CHECKOUTS_FOLDER,
  REUSABLE_HEAD_PREFIX,
} from '../../../tooling/cache-folder/snapshot-worktree.mts';
import { commit, useGitFixtures } from '../test-support/git-repository.mts';
import { writeFiles } from '../test-support/fixture-files.mts';
import { runGit } from '../repository/command.mts';
import { captureWorkingTree } from '../repository/git.mts';
import { isSparseWorktree, TEMPORARY_WORKTREE_PREFIX } from '../repository/worktree.mts';
import { removeStaleWorktrees } from '../worktrees/stale-worktrees.mts';
import { addReusableHeadWorktree, withReusableHeadWorktreeAsync } from './reusable-checkout.mts';

const temporaryRoot = temporaryRootMaker('nitpicker-reusable-head-');
const { createGitRepository } = useGitFixtures();
const PAST = new Date('2026-01-01T00:00:00Z');

function worktreeGitDir(worktreeRoot: string): string {
  const pointer = readFileSync(path.join(worktreeRoot, '.git'), 'utf8');
  return path.resolve(worktreeRoot, pointer.replace(/^gitdir:/u, '').trim());
}

function worktreeHeadFile(worktreeRoot: string): string {
  return path.join(worktreeGitDir(worktreeRoot), 'HEAD');
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe('reusable head checkout', () => {
  it('reuses the same folder and preserves mtimes of unchanged files and HEAD on clean and dirty runs', async () => {
    const cache = temporaryRoot();
    const environment = { XDG_CACHE_HOME: cache };
    const repository = createGitRepository({ 'a.txt': 'a\n', 'b.txt': 'b\n' });
    writeFiles(repository.root, { 'b.txt': 'dirty\n' });
    const firstSha = captureWorkingTree(repository.root, repository.baseSha);

    const firstRoot = await withReusableHeadWorktreeAsync(
      repository.root,
      { commitSha: firstSha, directoryName: 'head', warn: vi.fn(), environment },
      (root) => Promise.resolve(root),
    );
    for (const file of [
      path.join(firstRoot, 'a.txt'),
      path.join(firstRoot, 'b.txt'),
      worktreeHeadFile(firstRoot),
    ]) {
      utimesSync(file, PAST, PAST);
    }

    const repeatSha = captureWorkingTree(repository.root, repository.baseSha);
    expect(repeatSha).toBe(firstSha);

    const secondRoot = await withReusableHeadWorktreeAsync(
      repository.root,
      { commitSha: repeatSha, directoryName: 'head', warn: vi.fn(), environment },
      (root) => Promise.resolve(root),
    );

    expect(secondRoot).toBe(firstRoot);
    expect(statSync(path.join(secondRoot, 'a.txt')).mtimeMs).toBe(PAST.getTime());
    expect(statSync(path.join(secondRoot, 'b.txt')).mtimeMs).toBe(PAST.getTime());
    expect(statSync(worktreeHeadFile(secondRoot)).mtimeMs).toBe(PAST.getTime());

    writeFiles(repository.root, { 'b.txt': 'b2\n' });
    commit(repository.root, 'edit b');
    const secondSha = runGit(repository.root, ['rev-parse', 'HEAD']).trim();

    const thirdRoot = await withReusableHeadWorktreeAsync(
      repository.root,
      { commitSha: secondSha, directoryName: 'head', warn: vi.fn(), environment },
      (root) => {
        expect(readFileSync(path.join(root, 'b.txt'), 'utf8')).toBe('b2\n');
        return Promise.resolve(root);
      },
    );

    expect(thirdRoot).toBe(firstRoot);
    expect(statSync(path.join(thirdRoot, 'a.txt')).mtimeMs).toBe(PAST.getTime());
    expect(statSync(path.join(thirdRoot, 'b.txt')).mtimeMs).toBeGreaterThan(PAST.getTime());
  });

  it('removes untracked, ignored, modified, staged, and sibling files between runs', async () => {
    const cache = temporaryRoot();
    const environment = { XDG_CACHE_HOME: cache };
    const repository = createGitRepository({
      '.gitignore': 'ignored/\n',
      'a.txt': 'a\n',
      'b.txt': 'b\n',
    });

    const first = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment,
    });
    const external = temporaryRoot();
    writeFileSync(path.join(first.worktreeRoot, 'b.txt'), 'dirty\n');
    writeFileSync(path.join(first.worktreeRoot, 'staged.txt'), 'staged\n');
    runGit(first.worktreeRoot, ['add', 'staged.txt']);
    mkdirSync(path.join(first.worktreeRoot, 'ignored'), { recursive: true });
    writeFileSync(path.join(first.worktreeRoot, 'ignored', 'out.txt'), 'x');
    symlinkSync(external, path.join(first.worktreeRoot, 'node_modules'));
    writeFileSync(path.join(first.temporaryRoot, 'dependencies.lock'), '1');
    const siblingLocked = path.join(first.temporaryRoot, 'copied-pkg');
    mkdirSync(siblingLocked);
    writeFileSync(path.join(siblingLocked, 'index.js'), 'x');
    chmodSync(siblingLocked, 0o500);
    expect(first.remove()).toBeUndefined();
    expect(first.remove()).toBeUndefined();

    expect(existsSync(path.join(first.temporaryRoot, 'dependencies.lock'))).toBe(false);
    expect(existsSync(siblingLocked)).toBe(false);
    expect(existsSync(path.join(first.worktreeRoot, 'ignored'))).toBe(false);
    expect(existsSync(external)).toBe(true);

    writeFileSync(path.join(first.worktreeRoot, 'crash-leftover.txt'), 'left\n');
    writeFileSync(path.join(first.temporaryRoot, 'stale-sibling'), 'left\n');

    await withReusableHeadWorktreeAsync(
      repository.root,
      { commitSha: repository.baseSha, directoryName: 'head', warn: vi.fn(), environment },
      (root) => {
        expect(readFileSync(path.join(root, 'b.txt'), 'utf8')).toBe('b\n');
        expect(existsSync(path.join(root, 'staged.txt'))).toBe(false);
        expect(existsSync(path.join(root, 'crash-leftover.txt'))).toBe(false);
        expect(existsSync(path.join(path.dirname(root), 'stale-sibling'))).toBe(false);
        expect(runGit(root, ['status', '--porcelain', '--ignored'])).toBe('');
        return Promise.resolve();
      },
    );
  });

  it('uses a second slot for overlapping same-process checkouts without stealing slot 1', () => {
    const cache = temporaryRoot();
    const environment = { XDG_CACHE_HOME: cache };
    const repository = createGitRepository({ 'a.txt': 'a\n' });

    const first = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment,
    });
    const second = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment,
    });

    try {
      expect(path.basename(first.temporaryRoot)).toBe(REUSABLE_HEAD_PREFIX);
      expect(path.basename(second.temporaryRoot)).toBe(`${REUSABLE_HEAD_PREFIX}-2`);
      expect(second.worktreeRoot).not.toBe(first.worktreeRoot);
    } finally {
      second.remove();
      expect(existsSync(`${first.temporaryRoot}.lock`)).toBe(true);
      first.remove();
    }
  });

  it('recovers when the cached checkout is corrupted, turned sparse, attached to a branch, or owned by another repo', () => {
    const cache = temporaryRoot();
    const environment = { XDG_CACHE_HOME: cache };
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const other = createGitRepository({ 'other.txt': 'x\n' });

    const first = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment,
    });
    const sparseFile = path.join(worktreeGitDir(first.worktreeRoot), 'info', 'sparse-checkout');
    first.remove();

    mkdirSync(path.dirname(sparseFile), { recursive: true });
    writeFileSync(sparseFile, '/*\n');
    expect(isSparseWorktree(first.worktreeRoot)).toBe(true);
    const fromSparse = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment,
    });
    expect(isSparseWorktree(fromSparse.worktreeRoot)).toBe(false);
    runGit(fromSparse.worktreeRoot, ['checkout', '-q', '-b', 'stray-branch']);
    fromSparse.remove();

    const detached = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment,
    });
    expect(readFileSync(worktreeHeadFile(detached.worktreeRoot), 'utf8').trim()).toBe(
      repository.baseSha,
    );
    detached.remove();

    rmSync(first.worktreeRoot, { recursive: true, force: true });
    runGit(other.root, ['worktree', 'add', '--detach', first.worktreeRoot, other.baseSha]);
    const replaced = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment,
    });
    expect(readFileSync(path.join(replaced.worktreeRoot, 'a.txt'), 'utf8')).toBe('a\n');
    replaced.remove();

    writeFileSync(path.join(first.worktreeRoot, '.git'), 'gitdir: /nonexistent\n');
    const repaired = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment,
    });
    expect(repaired.worktreeRoot).toBe(first.worktreeRoot);
    expect(readFileSync(path.join(repaired.worktreeRoot, 'a.txt'), 'utf8')).toBe('a\n');
    repaired.remove();
  });

  it('throws on an invalid commit without discarding an existing healthy checkout', () => {
    const cache = temporaryRoot();
    const environment = { XDG_CACHE_HOME: cache };
    const repository = createGitRepository({ 'a.txt': 'a\n' });

    const first = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment,
    });
    utimesSync(path.join(first.worktreeRoot, 'a.txt'), PAST, PAST);
    first.remove();

    expect(() =>
      addReusableHeadWorktree(repository.root, {
        commitSha: 'missing-commit',
        directoryName: 'head',
        environment,
      }),
    ).toThrow(/missing-commit/u);

    const again = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment,
    });
    expect(again.worktreeRoot).toBe(first.worktreeRoot);
    expect(statSync(path.join(again.worktreeRoot, 'a.txt')).mtimeMs).toBe(PAST.getTime());
    again.remove();
  });

  it('falls back to a temporary worktree for base, sparse cones, blocked cache, or blocked folders.lock', () => {
    const repository = createGitRepository({ 'a.txt': 'a\n', 'sub/b.txt': 'b\n' });
    const blockedCache = temporaryRoot();
    mkdirSync(path.join(blockedCache, 'nitpicker'), { recursive: true });
    writeFileSync(path.join(blockedCache, 'nitpicker', HEAD_CHECKOUTS_FOLDER), 'blocked');

    const lockBlockedCache = temporaryRoot();
    mkdirSync(path.join(lockBlockedCache, 'nitpicker', HEAD_CHECKOUTS_FOLDER, 'folders.lock'), {
      recursive: true,
    });

    const base = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'base',
      environment: { XDG_CACHE_HOME: temporaryRoot() },
    });
    const sparse = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      cone: ['sub'],
      environment: { XDG_CACHE_HOME: temporaryRoot() },
    });
    const blocked = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment: { XDG_CACHE_HOME: blockedCache },
    });
    const lockBlocked = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment: { XDG_CACHE_HOME: lockBlockedCache },
    });

    const exhaustedCache = temporaryRoot();
    const firstExhausted = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment: { XDG_CACHE_HOME: exhaustedCache },
    });
    const projectFolder = path.dirname(firstExhausted.temporaryRoot);
    firstExhausted.remove();
    mkdirSync(path.join(projectFolder, `${REUSABLE_HEAD_PREFIX}.lock`), { recursive: true });
    for (const slot of Array.from({ length: 31 }, (_, index) => index + 2)) {
      mkdirSync(path.join(projectFolder, `${REUSABLE_HEAD_PREFIX}-${String(slot)}.lock`), {
        recursive: true,
      });
    }
    const exhausted = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment: { XDG_CACHE_HOME: exhaustedCache },
    });

    expect(path.basename(base.worktreeRoot)).toBe('base');
    expect(isSparseWorktree(sparse.worktreeRoot)).toBe(true);
    expect(blocked.worktreeRoot).not.toContain(HEAD_CHECKOUTS_FOLDER);
    expect(lockBlocked.worktreeRoot).not.toContain(HEAD_CHECKOUTS_FOLDER);
    expect(exhausted.worktreeRoot).not.toContain(HEAD_CHECKOUTS_FOLDER);
    const fallbacks = [base, sparse, blocked, lockBlocked, exhausted];
    for (const worktree of fallbacks) {
      worktree.remove();
    }
    expect(fallbacks.map(({ worktreeRoot }) => existsSync(worktreeRoot))).toEqual([
      false,
      false,
      false,
      false,
      false,
    ]);

    expect(() =>
      addReusableHeadWorktree(path.join(temporaryRoot(), 'missing-repo'), {
        commitSha: repository.baseSha,
        directoryName: 'head',
        environment: { XDG_CACHE_HOME: temporaryRoot() },
      }),
    ).toThrow('ENOENT');
  });

  it('is left untouched by stale-worktrees cleanup and releases its lock on signal cleanup', () => {
    const cache = temporaryRoot();
    const environment = { XDG_CACHE_HOME: cache };
    const repository = createGitRepository({ 'a.txt': 'a\n' });

    const worktree = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment,
    });
    const lockPath = `${worktree.temporaryRoot}.lock`;
    expect(existsSync(lockPath)).toBe(true);

    removeTrackedTemporaryPaths();
    expect(existsSync(lockPath)).toBe(false);
    expect(existsSync(worktree.worktreeRoot)).toBe(true);

    removeStaleWorktrees((args) => runGit(repository.root, args), TEMPORARY_WORKTREE_PREFIX);
    expect(existsSync(worktree.worktreeRoot)).toBe(true);
  });

  it('handles missing .git on release, warns on cleanup failure, and rethrows errors cleanly', async () => {
    const cache = temporaryRoot();
    const environment = { XDG_CACHE_HOME: cache };
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const cleanWarn = vi.fn();

    await expect(
      withReusableHeadWorktreeAsync(
        repository.root,
        { commitSha: repository.baseSha, directoryName: 'head', warn: cleanWarn, environment },
        (root) => {
          rmSync(path.join(root, '.git'));
          return Promise.reject(new Error('clean failure'));
        },
      ),
    ).rejects.toThrow('clean failure');
    expect(cleanWarn).not.toHaveBeenCalled();

    const warn = vi.fn();
    const result = await withReusableHeadWorktreeAsync(
      repository.root,
      { commitSha: repository.baseSha, directoryName: 'head', warn, environment },
      (root) => {
        const readOnly = path.join(root, 'locked-dir');
        mkdirSync(readOnly);
        writeFileSync(path.join(readOnly, 'file.txt'), 'x');
        chmodSync(readOnly, 0o500);
        return Promise.resolve({ root, readOnly });
      },
    );

    expect(warn).toHaveBeenCalledWith(
      expect.stringMatching(/^could not clean the reusable head checkout /u),
    );
    chmodSync(result.readOnly, 0o700);
    rmSync(result.readOnly, { recursive: true, force: true });

    const errorWarn = vi.fn();
    await expect(
      withReusableHeadWorktreeAsync(
        repository.root,
        { commitSha: repository.baseSha, directoryName: 'head', warn: errorWarn, environment },
        (root) => {
          const readOnly = path.join(root, 'locked-err');
          mkdirSync(readOnly);
          writeFileSync(path.join(readOnly, 'file.txt'), 'x');
          chmodSync(readOnly, 0o500);
          return Promise.reject(new Error('operation failed'));
        },
      ),
    ).rejects.toThrow('operation failed');
    expect(errorWarn).toHaveBeenCalledTimes(1);

    const recovered = addReusableHeadWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      environment,
    });
    expect(existsSync(path.join(recovered.worktreeRoot, 'locked-err'))).toBe(false);
    expect(realpathSync.native(recovered.worktreeRoot)).toBe(result.root);
    recovered.remove();
  });
});
