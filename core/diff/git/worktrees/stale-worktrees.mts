import { readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { isProcessAlive, isSameLiveProcess } from '../../../tooling/file-lock.mts';
import {
  processIdentity,
  processNamespace,
} from '../../../tooling/lock-owner/process-identity.mts';
import { attempt, valueOr } from '../../../../shared/values/attempt/attempt.mts';

const OWNER_FILE = 'owner';
const LISTED = 'worktree ';

type Git = (args: readonly string[]) => string;

export function recordOwner(temporaryRoot: string, pid: number = process.pid): void {
  const record = `${String(pid)}\n${processIdentity(pid) ?? ''}\n${processNamespace()}`;
  writeFileSync(path.join(temporaryRoot, OWNER_FILE), record);
}

function isAbandoned(temporaryRoot: string): boolean {
  const read = attempt(() => readFileSync(path.join(temporaryRoot, OWNER_FILE), 'utf8'));
  const [first, identity, namespace] = read.ok ? read.value.split(/\r?\n/u) : [];
  const pid = Number(first);
  if (!Number.isInteger(pid) || pid < 1 || namespace !== processNamespace()) {
    return false;
  }
  const probes = { isAlive: isProcessAlive, identityOf: processIdentity };
  return !isSameLiveProcess({ pid, identity }, probes);
}

function removeIfAbandoned(git: Git, worktreeRoot: string): void {
  const temporaryRoot = path.dirname(worktreeRoot);
  if (!isAbandoned(temporaryRoot)) {
    return;
  }
  attempt(() => {
    git(['worktree', 'remove', '--force', '--force', worktreeRoot]);
    rmSync(temporaryRoot, { recursive: true, force: true });
  });
}

function removeListed(git: Git, prefix: string): void {
  for (const line of git(['worktree', 'list', '--porcelain']).split(/\r?\n/u)) {
    const worktreeRoot = line.startsWith(LISTED) ? line.slice(LISTED.length).trim() : '';
    if (path.basename(path.dirname(worktreeRoot)).startsWith(prefix)) {
      removeIfAbandoned(git, path.normalize(worktreeRoot));
    }
  }
}

/** Removes the temporary worktrees that runs which were killed left registered. */
export function removeStaleWorktrees(git: Git, prefix: string): void {
  attempt(() => {
    removeListed(git, prefix);
  });
}

/**
 * Removes the temporary folders in `parent` whose run was killed, whatever repository they are of. For a parent in
 * memory: what stays there holds memory until the machine restarts.
 */
export function removeAbandonedFolders(git: Git, parent: string, prefix: string): void {
  const abandoned = valueOr(() => readdirSync(parent), [])
    .filter((name) => name.startsWith(prefix))
    .map((name) => path.join(parent, name))
    .filter(isAbandoned);
  if (abandoned.length === 0) {
    return;
  }
  removeStaleWorktrees(git, prefix);
  for (const folder of abandoned) {
    attempt(() => {
      rmSync(folder, { recursive: true, force: true });
    });
  }
}
