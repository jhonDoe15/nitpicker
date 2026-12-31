import path from 'node:path';
import { fixtureGit, useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';

type EngineWorktrees = { readonly root: string; readonly other: string };

export function useEngineWorktrees(
  prefix: string,
): (files: Readonly<Record<string, string>>) => EngineWorktrees {
  const fixtures = useGitFixtures();
  return function engineWorktrees(files: Readonly<Record<string, string>>) {
    const { root } = fixtures.createGitRepository(files, { prefix });
    const other = path.join(root, 'other worktree');
    fixtureGit(root, ['worktree', 'add', '--quiet', '--detach', other]);
    return { root, other };
  };
}

export function built(binary: string | undefined): string {
  if (binary === undefined) {
    throw new Error('No engine was prepared');
  }
  return binary;
}
