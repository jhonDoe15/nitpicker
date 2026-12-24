import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useGitFixtures } from '../test-support/git-repository.mts';
import {
  addTemporaryWorktree,
  isSparseWorktree,
  TEMPORARY_WORKTREE_PREFIX,
  withNamedTemporaryWorktree as withNamedWorktreeJs,
  withNamedTemporaryWorktreeAsync,
  withTemporaryWorktree as withWorktreeJs,
} from './worktree.mts';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';
import { runGit as runGitJs } from './command.mts';

type Warn = (message: string) => unknown;

const withTemporaryWorktree: <Result>(
  repositoryRoot: string,
  options: { readonly commitSha: string; readonly warn: Warn },
  operation: (root: string) => Result,
) => Result = withWorktreeJs;
const withNamedTemporaryWorktree: <Result>(
  repositoryRoot: string,
  options: { readonly commitSha: string; readonly directoryName: string; readonly warn: Warn },
  operation: (root: string) => Result,
) => Result = withNamedWorktreeJs;
const runGit: (repositoryRoot: string, args: readonly string[]) => string = runGitJs;
type FsRemoval = { readonly rmSync: typeof rmSync; readonly writeFileSync: typeof writeFileSync };

vi.mock('node:fs', async (importOriginal) => {
  const actual = await importOriginal<FsRemoval>();
  return { ...actual, rmSync: vi.fn(actual.rmSync), writeFileSync: vi.fn(actual.writeFileSync) };
});

const { createGitRepository } = useGitFixtures();
const { rmSync: actualRmSync, writeFileSync: actualWriteFileSync } =
  await vi.importActual<FsRemoval>('node:fs');
const leftovers: string[] = [];

afterEach(() => {
  vi.unstubAllEnvs();
  vi.mocked(rmSync).mockImplementation(actualRmSync);
  vi.mocked(writeFileSync).mockImplementation(actualWriteFileSync);
  for (const leftover of leftovers.splice(0)) {
    actualRmSync(leftover, { recursive: true, force: true });
  }
});

function failTemporaryRootRemoval() {
  vi.mocked(rmSync).mockImplementation((target, options) => {
    const targetPath = String(target);
    if (!path.basename(targetPath).startsWith(TEMPORARY_WORKTREE_PREFIX)) {
      actualRmSync(target, options);
      return;
    }
    leftovers.push(targetPath);
    throw Object.assign(new Error(`ENOTEMPTY: directory not empty, rmdir '${targetPath}/head'`), {
      code: 'ENOTEMPTY',
    });
  });
}

function registeredWorktrees(repositoryRoot: string): string[] {
  return runGit(repositoryRoot, ['worktree', 'list', '--porcelain'])
    .split('\n')
    .filter((line) => line.startsWith('worktree '));
}

describe('withTemporaryWorktree', () => {
  it('names the checked-out side in the directory the analyzers will print', () => {
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const warn = vi.fn();

    const base = withTemporaryWorktree(
      repository.root,
      { commitSha: repository.baseSha, warn },
      (root: string) => root,
    );
    const head = withNamedTemporaryWorktree(
      repository.root,
      { commitSha: repository.baseSha, directoryName: 'head', warn },
      (root: string) => root,
    );

    expect(path.basename(base)).toBe('base');
    expect(path.basename(head)).toBe('head');
    expect(path.basename(path.dirname(head)).slice(0, TEMPORARY_WORKTREE_PREFIX.length)).toBe(
      TEMPORARY_WORKTREE_PREFIX,
    );
    expect(warn).not.toHaveBeenCalled();
  });

  it('hands the analyzers the real path when the temp folder is reached through a link', () => {
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const scratch = realpathSync.native(mkdtempSync(path.join(tmpdir(), 'nitpicker-link-')));
    leftovers.push(scratch);
    const realTemp = path.join(scratch, 'real');
    const linkedTemp = path.join(scratch, 'linked');
    mkdirSync(realTemp);
    symlinkSync(realTemp, linkedTemp, 'junction');
    for (const name of ['TMPDIR', 'TMP', 'TEMP']) {
      vi.stubEnv(name, linkedTemp);
    }

    const root = withTemporaryWorktree(
      repository.root,
      { commitSha: repository.baseSha, warn: vi.fn() },
      (worktreeRoot: string) => worktreeRoot,
    );

    expect(path.dirname(path.dirname(root))).toBe(realTemp);
  });

  it('returns the result and warns when the folder cannot be removed after the operation', () => {
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const warn = vi.fn();
    failTemporaryRootRemoval();

    const result = withTemporaryWorktree(
      repository.root,
      { commitSha: repository.baseSha, warn },
      () => 'report',
    );

    expect(result).toBe('report');
    expect(warn.mock.calls).toEqual([
      [
        `could not remove the temporary worktree ${String(leftovers[0])} (ENOTEMPTY: directory not empty, rmdir '${String(leftovers[0])}/head'); delete it and run git worktree prune once the build has stopped`,
      ],
    ]);
  });

  it('throws the operation error first and still warns about the folder left behind', () => {
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const warn = vi.fn();
    failTemporaryRootRemoval();

    expect(() =>
      withTemporaryWorktree(repository.root, { commitSha: repository.baseSha, warn }, () => {
        throw new Error('java timed out after 60000 ms');
      }),
    ).toThrow('java timed out after 60000 ms');
    expect(warn).toHaveBeenCalledTimes(1);
  });

  it('deletes the folder and unregisters the worktree when git cannot remove it', () => {
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const warn = vi.fn();

    const worktreeRoot = withTemporaryWorktree(
      repository.root,
      { commitSha: repository.baseSha, warn },
      (root: string) => {
        writeFileSync(path.join(root, '.git'), 'gitdir: /nonexistent\n');
        return root;
      },
    );

    expect(warn).not.toHaveBeenCalled();
    expect(existsSync(path.dirname(worktreeRoot))).toBe(false);
    expect(registeredWorktrees(repository.root)).toEqual([`worktree ${repository.root}`]);
  });

  it('prunes the registration of a locked worktree whose folder it had to delete', () => {
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const warn = vi.fn();

    const worktreeRoot = withTemporaryWorktree(
      repository.root,
      { commitSha: repository.baseSha, warn },
      (root: string) => {
        runGit(repository.root, ['worktree', 'lock', root]);
        return root;
      },
    );

    expect(warn).not.toHaveBeenCalled();
    expect(existsSync(path.dirname(worktreeRoot))).toBe(false);
    expect(registeredWorktrees(repository.root)).toEqual([
      `worktree ${repository.root}`,
      `worktree ${worktreeRoot}`,
    ]);
  });

  it('warns when git can neither remove nor prune the worktree', () => {
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const warn = vi.fn();

    const worktreeRoot = withTemporaryWorktree(
      repository.root,
      { commitSha: repository.baseSha, warn },
      (root: string) => {
        actualRmSync(path.join(repository.root, '.git'), { recursive: true, force: true });
        return root;
      },
    );

    expect(existsSync(path.dirname(worktreeRoot))).toBe(false);
    expect(warn).toHaveBeenCalledTimes(1);
  });

  it('runs an asynchronous operation in the named worktree and removes it afterwards', async () => {
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const warn = vi.fn();

    const root = await withNamedTemporaryWorktreeAsync(
      repository.root,
      { commitSha: repository.baseSha, directoryName: 'head', warn },
      (worktreeRoot) => Promise.resolve(worktreeRoot),
    );

    expect(path.basename(root)).toBe('head');
    expect(existsSync(root)).toBe(false);
    expect(warn).not.toHaveBeenCalled();
  });

  it('does not run an asynchronous operation when git could not add the worktree', async () => {
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const warn = vi.fn();
    const operation = vi.fn(() => Promise.resolve('never'));

    await expect(
      withNamedTemporaryWorktreeAsync(
        repository.root,
        { commitSha: 'missing-commit', directoryName: 'head', warn },
        operation,
      ),
    ).rejects.toThrow(/missing-commit/u);
    expect(operation).not.toHaveBeenCalled();
    expect(registeredWorktrees(repository.root)).toEqual([`worktree ${repository.root}`]);
  });

  it('removes only the folder when git could not add the worktree', () => {
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const warn = vi.fn();

    expect(() =>
      withTemporaryWorktree(repository.root, { commitSha: 'missing-commit', warn }, () => 'never'),
    ).toThrow(/missing-commit/u);
    expect(warn).not.toHaveBeenCalled();
    expect(registeredWorktrees(repository.root)).toEqual([`worktree ${repository.root}`]);
  });
});

const SPLIT_REPOSITORY = {
  'README.md': 'top\n',
  'services/orders/settings.gradle': "include 'api'\n",
  'services/orders/api/src/Order.java': 'class Order {}\n',
  'services/billing/settings.gradle': '',
  'services/billing/src/Bill.java': 'class Bill {}\n',
  'services/shared.txt': 'beside the parent\n',
  'tools/lint/Rule.java': 'class Rule {}\n',
};

function checkedOutFiles(root: string): string[] {
  return Object.keys(SPLIT_REPOSITORY).filter((file) => existsSync(path.join(root, file)));
}

describe('sparse head checkout', () => {
  it('checks out only the cone, keeps git status clean and leaves the repository config alone', () => {
    const repository = createGitRepository(SPLIT_REPOSITORY);
    const configBefore = readFileSync(path.join(repository.root, '.git', 'config'), 'utf8');

    const worktree = addTemporaryWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      cone: ['services/orders'],
    });
    const root = worktree.worktreeRoot;

    expect(checkedOutFiles(root)).toEqual([
      'README.md',
      'services/orders/settings.gradle',
      'services/orders/api/src/Order.java',
      'services/shared.txt',
    ]);
    expect(runGit(root, ['status', '--porcelain'])).toBe('');
    expect(runGit(root, ['diff', '--name-only', 'HEAD'])).toBe('');
    expect(runGit(root, ['ls-files', '--modified', '--deleted'])).toBe('');
    expect(projectFilePaths(path.join(root, 'services', 'orders'))).toEqual([
      'api/src/Order.java',
      'settings.gradle',
    ]);
    expect(isSparseWorktree(root)).toBe(true);
    expect(readFileSync(path.join(repository.root, '.git', 'config'), 'utf8')).toBe(configBefore);
    expect(worktree.remove()).toBeUndefined();
    expect(registeredWorktrees(repository.root)).toEqual([`worktree ${repository.root}`]);
  });

  it('checks out every folder of a shared cone, nested ones once', () => {
    const repository = createGitRepository(SPLIT_REPOSITORY);

    const worktree = addTemporaryWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      cone: ['services/orders', 'services/billing', 'services/orders/api'],
    });

    expect(checkedOutFiles(worktree.worktreeRoot)).toEqual([
      'README.md',
      'services/orders/settings.gradle',
      'services/orders/api/src/Order.java',
      'services/billing/settings.gradle',
      'services/billing/src/Bill.java',
      'services/shared.txt',
    ]);
    expect(runGit(worktree.worktreeRoot, ['status', '--porcelain'])).toBe('');
    worktree.remove();
  });

  it('checks out the sibling folders inside a cone folder that also lists one of its subfolders', () => {
    const repository = createGitRepository({
      ...SPLIT_REPOSITORY,
      'services/orders/web/index.txt': 'page\n',
    });

    const worktree = addTemporaryWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      cone: ['services/orders/api', 'services/orders'],
    });

    expect(
      ['services/orders/web/index.txt', 'services/orders/api/src/Order.java'].map((file) =>
        existsSync(path.join(worktree.worktreeRoot, file)),
      ),
    ).toEqual([true, true]);
    worktree.remove();
  });

  it('redoes the worktree as a full checkout when the links of the cone cannot be checked', () => {
    const repository = createGitRepository(SPLIT_REPOSITORY);

    const worktree = addTemporaryWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      cone: ['services/orders', 'services/missing'],
    });

    expect(checkedOutFiles(worktree.worktreeRoot)).toEqual(Object.keys(SPLIT_REPOSITORY));
    worktree.remove();
  });

  it('unregisters the worktree and deletes its folder when the sparse checkout fails', () => {
    const repository = createGitRepository(SPLIT_REPOSITORY);
    vi.mocked(writeFileSync).mockImplementation((file, data, options) => {
      if (String(file).endsWith('sparse-checkout')) {
        throw new Error('EACCES: permission denied');
      }
      actualWriteFileSync(file, data, options);
    });

    expect(() =>
      addTemporaryWorktree(repository.root, {
        commitSha: repository.baseSha,
        directoryName: 'head',
        cone: ['services/orders'],
      }),
    ).toThrow('EACCES: permission denied');
    expect(registeredWorktrees(repository.root)).toEqual([`worktree ${repository.root}`]);
  });

  it('checks out everything without a cone and tells a full checkout from a sparse one', () => {
    const repository = createGitRepository(SPLIT_REPOSITORY);

    const worktree = addTemporaryWorktree(repository.root, {
      commitSha: repository.baseSha,
      directoryName: 'head',
      cone: [],
    });

    expect(checkedOutFiles(worktree.worktreeRoot)).toEqual(Object.keys(SPLIT_REPOSITORY));
    expect(isSparseWorktree(worktree.worktreeRoot)).toBe(false);
    expect(isSparseWorktree(repository.root)).toBe(false);
    worktree.remove();
  });
});
