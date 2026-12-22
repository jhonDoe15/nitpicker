import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../test-support/git-repository.mts';
import { runGit } from '../repository/command.mts';
import { withTemporaryWorktree } from '../repository/worktree.mts';
import { removeTrackedTemporaryPaths } from '../../../tooling/temporary-files.mts';
import { recordOwner, removeStaleWorktrees } from './stale-worktrees.mts';

const { temporaryRoot: fixtureRoot } = useGitFixtures();
const PREFIX = 'nitpicker-diff-';

function repository(): string {
  const root = fixtureRoot('nitpicker-stale-worktrees-');
  runGit(root, ['init', '--quiet']);
  runGit(root, [
    '-c',
    'user.name=a',
    '-c',
    'user.email=a@example.com',
    'commit',
    '--quiet',
    '--allow-empty',
    '-m',
    'first',
  ]);
  return root;
}

function worktreeOf(root: string, owner: number | undefined): string {
  const temporaryRoot = mkdtempSync(path.join(fixtureRoot('nitpicker-stale-tmp-'), PREFIX));
  const worktreeRoot = path.join(temporaryRoot, 'base');
  runGit(root, ['worktree', 'add', '--quiet', '--detach', worktreeRoot, 'HEAD']);
  if (owner !== undefined) {
    recordOwner(temporaryRoot, owner);
  }
  return worktreeRoot;
}

function endedProcess(): number {
  return spawnSync(process.execPath, ['--eval', '']).pid;
}

describe('removeStaleWorktrees', () => {
  it('removes only the worktrees whose owner has ended', () => {
    const root = repository();
    const abandoned = worktreeOf(root, endedProcess());
    const running = worktreeOf(root, process.pid);
    const unowned = worktreeOf(root, undefined);

    removeStaleWorktrees(root, PREFIX);

    expect([abandoned, running, unowned].map((folder) => existsSync(folder))).toEqual([
      false,
      true,
      true,
    ]);
    expect(runGit(root, ['worktree', 'list'])).not.toContain(path.basename(path.dirname(abandoned)));
  });

  it('does nothing outside a repository', () => {
    const folder = fixtureRoot('nitpicker-stale-none-');

    expect(() => {
      removeStaleWorktrees(folder, PREFIX);
    }).not.toThrow();
  });
});

describe('a temporary worktree of an interrupted run', () => {
  it('is removed and unregistered by the cleanup that runs on a signal', () => {
    const root = repository();
    const commitSha = runGit(root, ['rev-parse', 'HEAD']).trim();

    const left = withTemporaryWorktree(root, { commitSha, warn: undefined }, (worktreeRoot) => {
      removeTrackedTemporaryPaths();
      return existsSync(worktreeRoot);
    });

    expect(left).toBe(false);
    expect(runGit(root, ['worktree', 'list']).trim().split('\n')).toHaveLength(1);
  });
});
