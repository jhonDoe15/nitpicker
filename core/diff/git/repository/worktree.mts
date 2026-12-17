import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runGit } from './command.mts';
import { realTemporaryDirectory } from '../../../tooling/temporary-files.mts';
import { firstErrorLine } from '../../../../shared/messages/error-chain.mts';
import { byText } from '../../../../shared/text-order/by-text.mts';

const REMOVAL_RETRIES = 10;
const REMOVAL_RETRY_DELAY_MS = 100;

export const TEMPORARY_WORKTREE_PREFIX = 'nitpicker-diff-';

type Attempt<T> =
  { readonly ok: true; readonly value: T } | { readonly ok: false; readonly error: unknown };

type Worktree = {
  readonly added: Attempt<string>;
  readonly worktreeRoot: string;
  readonly temporaryRoot: string;
  readonly remove: () => string | undefined;
};

/**
 * `cone` lists repository-relative POSIX folders; when given, only they and the files beside their
 * parents are checked out.
 */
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
    runGit(repositoryRoot, ['worktree', 'remove', '--force', worktreeRoot]),
  );
  if (!removed.ok) {
    runGit(repositoryRoot, ['worktree', 'prune']);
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
    ? attempt(() => runGit(repositoryRoot, ['worktree', 'remove', '--force', worktreeRoot]))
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

const firstLine: (error: unknown) => string = firstErrorLine;

function leftoverWarning(temporaryRoot: string, error: unknown): string {
  return `could not remove the temporary worktree ${temporaryRoot} (${firstLine(error)}); delete it and run git worktree prune once the build has stopped`;
}

export function withTemporaryWorktree<T>(
  repositoryRoot: string,
  {
    commitSha,
    warn,
  }: { readonly commitSha: string; readonly warn: ((message: string) => void) | undefined },
  operation: (worktreeRoot: string) => T,
): T {
  return withNamedTemporaryWorktree(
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

function parentsOf(folder: string): string[] {
  const parts = folder.split('/');
  return parts.slice(0, -1).map((_part, index) => parts.slice(0, index + 1).join('/'));
}

// The pattern file `git sparse-checkout set --cone` would write: a parent keeps only its own files.
function conePatterns(cone: readonly string[]): string {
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

// The sparse settings go on the checkout command line, not in config: `git sparse-checkout set`
// would turn on extensions.worktreeConfig in the user's repository. The skip-worktree bits the
// checkout leaves in the worktree's own index keep later status, diff and ls-files calls clean
// without the setting.
function checkOut(
  repositoryRoot: string,
  {
    commitSha,
    worktreeRoot,
    cone,
  }: Omit<WorktreeRequest, 'directoryName'> & { worktreeRoot: string },
): void {
  if (cone === undefined || cone.length === 0) {
    runGit(repositoryRoot, ['worktree', 'add', '--detach', worktreeRoot, commitSha]);
    return;
  }
  runGit(repositoryRoot, ['worktree', 'add', '--no-checkout', '--detach', worktreeRoot, commitSha]);
  const patterns = sparsePatternsFile(worktreeRoot);
  mkdirSync(path.dirname(patterns), { recursive: true });
  writeFileSync(patterns, conePatterns(cone));
  runGit(worktreeRoot, [
    '-c',
    'core.sparseCheckout=true',
    '-c',
    'core.sparseCheckoutCone=true',
    'checkout',
    '--detach',
    commitSha,
  ]);
}

function addWorktree(
  repositoryRoot: string,
  { commitSha, directoryName, cone }: WorktreeRequest,
): Worktree {
  const temporaryRoot = mkdtempSync(path.join(realTemporaryDirectory(), TEMPORARY_WORKTREE_PREFIX));
  const worktreeRoot = path.join(temporaryRoot, directoryName);
  const added = attempt(() => {
    checkOut(repositoryRoot, { commitSha, worktreeRoot, cone });
    return worktreeRoot;
  });
  function remove(): string | undefined {
    const cleanupError = removeWorktree(repositoryRoot, {
      worktreeRoot,
      temporaryRoot,
      created: existsSync(path.join(worktreeRoot, '.git')),
    });
    return cleanupError === undefined ? undefined : leftoverWarning(temporaryRoot, cleanupError);
  }
  return { added, worktreeRoot, temporaryRoot, remove };
}

export function addTemporaryWorktree(repositoryRoot: string, request: WorktreeRequest): Worktree {
  const worktree = addWorktree(repositoryRoot, request);
  if (!worktree.added.ok) {
    worktree.remove();
    throw worktree.added.error;
  }
  return worktree;
}

export function withNamedTemporaryWorktree<T>(
  repositoryRoot: string,
  {
    warn,
    ...request
  }: WorktreeRequest & { readonly warn: ((message: string) => void) | undefined },
  operation: (worktreeRoot: string) => T,
): T {
  const worktree = addWorktree(repositoryRoot, request);
  const outcome = worktree.added.ok
    ? attempt(() => operation(worktree.worktreeRoot))
    : worktree.added;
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
