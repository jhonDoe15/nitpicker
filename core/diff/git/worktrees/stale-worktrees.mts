import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runGit } from '../repository/command.mts';
import { isProcessAlive } from '../../../tooling/file-lock.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';

const OWNER_FILE = 'owner';
const LISTED = 'worktree ';

const swept = new Set<string>();

export function recordOwner(temporaryRoot: string, pid: number = process.pid): void {
  writeFileSync(path.join(temporaryRoot, OWNER_FILE), String(pid));
}

function ownerOf(temporaryRoot: string): number | undefined {
  const read = attempt(() => readFileSync(path.join(temporaryRoot, OWNER_FILE), 'utf8'));
  const pid = read.ok ? Number(read.value) : Number.NaN;
  return Number.isInteger(pid) && pid > 0 ? pid : undefined;
}

function removeIfAbandoned(repositoryRoot: string, worktreeRoot: string): void {
  const temporaryRoot = path.dirname(worktreeRoot);
  const owner = ownerOf(temporaryRoot);
  if (owner === undefined || isProcessAlive(owner)) {
    return;
  }
  attempt(() => {
    runGit(repositoryRoot, ['worktree', 'remove', '--force', worktreeRoot]);
    rmSync(temporaryRoot, { recursive: true, force: true });
  });
}

function removeListed(repositoryRoot: string, prefix: string): void {
  const listing = runGit(repositoryRoot, ['worktree', 'list', '--porcelain']);
  for (const line of listing.split('\n')) {
    const worktreeRoot = line.startsWith(LISTED) ? line.slice(LISTED.length).trim() : '';
    if (path.basename(path.dirname(worktreeRoot)).startsWith(prefix)) {
      removeIfAbandoned(repositoryRoot, path.normalize(worktreeRoot));
    }
  }
}

/** Removes the temporary worktrees that runs which were killed left registered; once per repository. */
export function removeStaleWorktrees(repositoryRoot: string, prefix: string): void {
  if (swept.has(repositoryRoot)) {
    return;
  }
  swept.add(repositoryRoot);
  attempt(() => {
    removeListed(repositoryRoot, prefix);
  });
}
