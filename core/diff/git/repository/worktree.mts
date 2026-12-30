import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runGit } from './command.mts';
import { coneBreaksLinks, parentsOf } from './cone-links.mts';
import { realTemporaryDirectory, trackCleanup } from '../../../tooling/temporary-files.mts';
import { recordOwner, removeStaleWorktrees } from '../worktrees/stale-worktrees.mts';
import { firstErrorLine } from '../../../../shared/messages/error-chain.mts';
import { byText } from '../../../../shared/text-order/by-text.mts';

const REMOVAL_RETRIES = 10;
const REMOVAL_RETRY_DELAY_MS = 100;
const WORKTREE = 'worktree';
const DETACH = '--detach';

export const TEMPORARY_WORKTREE_PREFIX = 'nitpicker-diff-';

type Attempt<T> =
  { readonly ok: true; readonly value: T } | { readonly ok: false; readonly error: unknown };

export type Worktree = {
  readonly added: Attempt<string>;
  readonly worktreeRoot: string;
  readonly temporaryRoot: string;
  readonly remove: () => string | undefined;
};

type AddedWorktree = {
  readonly added: Attempt<string>;
  readonly worktreeRoot: string;
  readonly temporaryRoot: string;
  readonly created: boolean;
};

type WorktreeRequest = {
  readonly commitSha: string;
  readonly directoryName: string;
  readonly cone?: readonly string[] | undefined;
};

function attempt<T>(operation: () => T): Attempt<T> {
  try {
    return { ok: true, value: operation() };
  } catch (error) {
    return { ok: false, error };
  }
}

function unregisterWorktree(repositoryRoot: string, worktreeRoot: string): void {
  const removed = attempt(() =>
    runGit(repositoryRoot, [WORKTREE, 'remove', '--force', worktreeRoot]),
  );
  if (!removed.ok) {
    runGit(repositoryRoot, [WORKTREE, 'prune']);
  }
}

function removeWorktree(
  repositoryRoot: string,
  {
    worktreeRoot,
    temporaryRoot,
    created,
  }: { readonly worktreeRoot: string; readonly temporaryRoot: string; readonly created: boolean },
): unknown {
  const removed: Attempt<unknown> = created
    ? attempt(() => runGit(repositoryRoot, [WORKTREE, 'remove', '--force', worktreeRoot]))
    : { ok: true, value: undefined };
  const deleted = attempt(() => {
    rmSync(temporaryRoot, {
      recursive: true,
      force: true,
      maxRetries: REMOVAL_RETRIES,
      retryDelay: REMOVAL_RETRY_DELAY_MS,
    });
  });
  if (!deleted.ok) {
    return deleted.error;
  }
  if (removed.ok) {
    return undefined;
  }
  const unregistered = attempt(() => {
    unregisterWorktree(repositoryRoot, worktreeRoot);
  });
  return unregistered.ok ? undefined : unregistered.error;
}

function leftoverWarning(temporaryRoot: string, error: unknown): string {
  return `could not remove the temporary worktree ${temporaryRoot} (${firstErrorLine(error)}); delete it and run git worktree prune once the build has stopped`;
}

type BaseWorktreeRequest = {
  readonly commitSha: string;
  readonly warn: ((message: string) => void) | undefined;
};

export function withTemporaryWorktree<T>(
  repositoryRoot: string,
  { commitSha, warn }: BaseWorktreeRequest,
  operation: (worktreeRoot: string) => T,
): T {
  return withNamedTemporaryWorktree(
    repositoryRoot,
    { commitSha, directoryName: 'base', warn },
    operation,
  );
}

export function withTemporaryWorktreeAsync<T>(
  repositoryRoot: string,
  { commitSha, warn }: BaseWorktreeRequest,
  operation: (worktreeRoot: string) => Promise<T>,
): Promise<T> {
  return withNamedTemporaryWorktreeAsync(
    repositoryRoot,
    { commitSha, directoryName: 'base', warn },
    operation,
  );
}

function sparsePatternsFile(worktreeRoot: string): string {
  const pointer = readFileSync(path.join(worktreeRoot, '.git'), 'utf8');
  const gitDirectory = path.resolve(worktreeRoot, pointer.replace(/^gitdir:/u, '').trim());
  return path.join(gitDirectory, 'info', 'sparse-checkout');
}

/** True when `worktreeRoot` was added with a cone, so files outside it are missing on purpose. */
export function isSparseWorktree(worktreeRoot: string): boolean {
  const found = attempt(() => existsSync(sparsePatternsFile(worktreeRoot)));
  return found.ok && found.value;
}

function sparseCheckoutConePatterns(cone: readonly string[]): string {
  const leaves = new Set(
    cone.filter((folder) => !cone.some((other) => folder.startsWith(`${other}/`))),
  );
  const folders = [...new Set([...leaves].flatMap((leaf) => [...parentsOf(leaf), leaf]))];
  const lines = folders
    .toSorted(byText)
    .flatMap((folder) =>
      leaves.has(folder) ? [`/${folder}/`] : [`/${folder}/`, `!/${folder}/*/`],
    );
  return ['/*', '!/*/', ...lines, ''].join('\n');
}

function checkOutCone(
  repositoryRoot: string,
  worktreeRoot: string,
  { commitSha, cone }: { readonly commitSha: string; readonly cone: readonly string[] },
): string {
  const patterns = sparsePatternsFile(worktreeRoot);
  mkdirSync(path.dirname(patterns), { recursive: true });
  writeFileSync(patterns, sparseCheckoutConePatterns(cone));
  runGit(worktreeRoot, [
    '-c',
    'core.sparseCheckout=true',
    '-c',
    'core.sparseCheckoutCone=true',
    'checkout',
    DETACH,
    commitSha,
  ]);
  const linksChecked = attempt(() => coneBreaksLinks(worktreeRoot, { commitSha, cone }));
  if (!linksChecked.ok || linksChecked.value) {
    unregisterWorktree(repositoryRoot, worktreeRoot);
    runGit(repositoryRoot, [WORKTREE, 'add', DETACH, worktreeRoot, commitSha]);
  }
  return worktreeRoot;
}

function addWorktree(
  repositoryRoot: string,
  { commitSha, directoryName, cone = [] }: WorktreeRequest,
): Worktree {
  removeStaleWorktrees((args) => runGit(repositoryRoot, args), TEMPORARY_WORKTREE_PREFIX);
  const temporaryRoot = mkdtempSync(path.join(realTemporaryDirectory(), TEMPORARY_WORKTREE_PREFIX));
  recordOwner(temporaryRoot);
  const worktreeRoot = path.join(temporaryRoot, directoryName);
  const sparse = cone.length > 0;
  const registered = attempt(() => {
    const checkout = sparse ? ['--no-checkout'] : [];
    runGit(repositoryRoot, [WORKTREE, 'add', ...checkout, DETACH, worktreeRoot, commitSha]);
    return worktreeRoot;
  });
  const added =
    registered.ok && sparse
      ? attempt(() => checkOutCone(repositoryRoot, worktreeRoot, { commitSha, cone }))
      : registered;
  return trackedWorktree(repositoryRoot, {
    added,
    worktreeRoot,
    temporaryRoot,
    created: registered.ok,
  });
}

/** A worktree in a temporary folder of its own, which goes with it, also when the run is stopped. */
export function trackedWorktree(
  repositoryRoot: string,
  { added, worktreeRoot, temporaryRoot, created }: AddedWorktree,
): Worktree {
  function discard(): unknown {
    return removeWorktree(repositoryRoot, { worktreeRoot, temporaryRoot, created });
  }
  const forget = trackCleanup(discard);
  function remove(): string | undefined {
    forget();
    const cleanupError = discard();
    return cleanupError === undefined ? undefined : leftoverWarning(temporaryRoot, cleanupError);
  }
  return { added, worktreeRoot, temporaryRoot, remove };
}

/**
 * With a `cone` of repository-relative folders, checks out only them and the files beside their
 * parents, with the sparse settings on the command line (`git sparse-checkout set` would turn on
 * extensions.worktreeConfig in the user's repository). A link in the checked-out cone that points
 * at a path the cone left out or filled only in part, or a failure while checking the links,
 * redoes the worktree as a full checkout, so no caller depends on the cone being predicted right.
 */
export function addTemporaryWorktree(repositoryRoot: string, request: WorktreeRequest): Worktree {
  const worktree = addWorktree(repositoryRoot, request);
  if (!worktree.added.ok) {
    worktree.remove();
    throw worktree.added.error;
  }
  return worktree;
}

type WarnedRequest = WorktreeRequest & {
  readonly warn: ((message: string) => void) | undefined;
};

function settledWorktree<T>(
  worktree: Worktree,
  outcome: Attempt<T>,
  warn: WarnedRequest['warn'],
): T {
  const warning = worktree.remove();
  if (!outcome.ok) {
    attempt(() => {
      if (warning !== undefined) {
        warn?.(warning);
      }
    });
    throw outcome.error;
  }
  if (warning !== undefined) {
    warn?.(warning);
  }
  return outcome.value;
}

export function withNamedTemporaryWorktree<T>(
  repositoryRoot: string,
  { warn, ...request }: WarnedRequest,
  operation: (worktreeRoot: string) => T,
): T {
  const worktree = addWorktree(repositoryRoot, request);
  const outcome = worktree.added.ok
    ? attempt(() => operation(worktree.worktreeRoot))
    : worktree.added;
  return settledWorktree(worktree, outcome, warn);
}

async function attemptAsync<T>(operation: () => Promise<T>): Promise<Attempt<T>> {
  try {
    return { ok: true, value: await operation() };
  } catch (error) {
    return { ok: false, error };
  }
}

export async function withNamedTemporaryWorktreeAsync<T>(
  repositoryRoot: string,
  { warn, ...request }: WarnedRequest,
  operation: (worktreeRoot: string) => Promise<T>,
): Promise<T> {
  const worktree = addWorktree(repositoryRoot, request);
  const outcome = worktree.added.ok
    ? await attemptAsync(() => operation(worktree.worktreeRoot))
    : worktree.added;
  return settledWorktree(worktree, outcome, warn);
}
