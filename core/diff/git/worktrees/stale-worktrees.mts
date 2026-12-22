import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runGit } from '../repository/command.mts';
import { isProcessAlive, isSameLiveProcess } from '../../../tooling/file-lock.mts';
import {
  processIdentity,
  processNamespace,
} from '../../../tooling/lock-owner/process-identity.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';

const OWNER_FILE = 'owner';
const LISTED = 'worktree ';

const swept = new Set<string>();

export function recordOwner(temporaryRoot: string, pid: number = process.pid): void {
  const lines = [String(pid), processIdentity(pid) ?? '', processNamespace() ?? ''];
  writeFileSync(path.join(temporaryRoot, OWNER_FILE), lines.join('\n'));
}

/** True only when the owner is recorded, ran among these process ids and has ended. */
function isAbandoned(temporaryRoot: string): boolean {
  const read = attempt(() => readFileSync(path.join(temporaryRoot, OWNER_FILE), 'utf8'));
  const [first, identity, namespace] = read.ok ? read.value.split('\n') : [];
  const pid = Number(first);
  if (!Number.isInteger(pid) || pid < 1 || namespace !== (processNamespace() ?? '')) {
    return false;
  }
  const probes = { isAlive: isProcessAlive, identityOf: processIdentity };
  return !isSameLiveProcess({ pid, identity }, probes);
}

function removeIfAbandoned(repositoryRoot: string, worktreeRoot: string): void {
  const temporaryRoot = path.dirname(worktreeRoot);
  if (!isAbandoned(temporaryRoot)) {
    return;
  }
  attempt(() => {
    runGit(repositoryRoot, ['worktree', 'remove', '--force', '--force', worktreeRoot]);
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
