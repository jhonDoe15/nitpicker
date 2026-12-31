import path from 'node:path';
import { commitOf } from '../../../diff/git/repository/base-ref.mts';
import { captureWorkingTree } from '../../../diff/git/repository/git.mts';
import { addTemporaryWorktree } from '../../../diff/git/repository/worktree.mts';
import { addReusableHeadWorktree } from '../../../diff/git/head-checkout/reusable-checkout.mts';
import { runWorkingTree } from '../../../diff/reporting/run-stamp/run-stamp.mts';
import { listCheckoutForRun } from '../../../../shared/project-files/project-files.mts';
import type { CliOptions } from '../../../cli-context.mts';
import type { MonorepoCli, PlanProject, ProjectRow } from '../../project-types.mts';
import type { RunContext, SharedBase } from './project-rows.mts';
import { DESCRIPTORS, type HeadCommit } from '../../../languages/descriptors.mts';

const { gradleHeadCone } = DESCRIPTORS.java.discovery;

type Rows = readonly ProjectRow[] | Promise<readonly ProjectRow[]>;
type Added = {
  readonly worktreeRoot: string;
  readonly temporaryRoot: string;
  readonly remove: () => string | undefined;
};
type Checkout = {
  readonly repositoryRoot: string;
  readonly commitSha: string;
  readonly directoryName: string;
  readonly cone?: readonly string[] | undefined;
};

async function releasedWhenSettled(
  pending: Promise<readonly ProjectRow[]>,
  release: () => void,
): Promise<readonly ProjectRow[]> {
  try {
    return await pending;
  } finally {
    release();
  }
}

function releasedAfter(rows: Rows, release: () => void): Rows {
  if (rows instanceof Promise) {
    return releasedWhenSettled(rows, release);
  }
  release();
  return rows;
}

export function sharedCheckout(
  { repositoryRoot, ...request }: Checkout,
  context: {
    readonly cli: Pick<MonorepoCli, 'stderr'>;
    readonly add?: typeof addTemporaryWorktree;
  },
  run: (added: Added) => Rows,
): Rows {
  const added = (context.add ?? addTemporaryWorktree)(repositoryRoot, request);
  function release(): void {
    const warning = added.remove();
    if (warning !== undefined) {
      context.cli.stderr.write(`nitpicker: ${warning}\n`);
    }
  }
  try {
    listCheckoutForRun(added.worktreeRoot);
    return releasedAfter(run(added), release);
  } catch (error) {
    release();
    throw error;
  }
}

export function sharedWorktreeOf(
  added: Added,
  { repositoryRoot, commitSha }: Pick<Checkout, 'repositoryRoot' | 'commitSha'>,
  sharers: readonly PlanProject[],
): SharedBase {
  return {
    worktree: {
      root: added.worktreeRoot,
      repositoryRoot,
      commitSha,
      lockPath: path.join(added.temporaryRoot, 'dependencies.lock'),
    },
    sharers: new Set(sharers.map(({ path: folder }) => folder)),
  };
}

export function withSharedHead(
  {
    repositoryRoot,
    sharers,
  }: { readonly repositoryRoot: string; readonly sharers: readonly PlanProject[] },
  context: RunContext,
  run: (context: RunContext) => Rows,
): Rows {
  const headSha = commitOf(repositoryRoot, 'HEAD');
  if (context.cli.options.staged || sharers.length < 2 || headSha === undefined) {
    return run(context);
  }
  const folders = sharers.map(({ absolute }) => absolute);
  const workingTree = runWorkingTree(repositoryRoot, context.outputRoot, folders);
  const commitSha = captureWorkingTree(repositoryRoot, headSha);
  const cone = sharedCone({ repositoryRoot, commitSha }, sharers, context.cli);
  const add: typeof addTemporaryWorktree = (repo, request) =>
    addReusableHeadWorktree(repo, { ...request, environment: context.cli.environment });
  return sharedCheckout(
    { repositoryRoot, commitSha, directoryName: 'head', cone },
    { ...context, add },
    (added) => {
      const { worktree, ...shared } = sharedWorktreeOf(
        added,
        { repositoryRoot, commitSha },
        sharers,
      );
      return run({ ...context, sharedHead: { ...shared, worktree: { ...worktree, workingTree } } });
    },
  );
}

/**
 * The cone of a shared head is the union of the sharers' folders, and only when every sharer is a
 * java-preset Gradle build that stays inside its own folder; otherwise the shared head is a full checkout. Only
 * `--all` snapshots use it, because only the snapshot runs again in a full checkout when a tool
 * misses a file.
 */
export function sharedCone(
  head: HeadCommit,
  sharers: readonly PlanProject[],
  { options, stderr }: Pick<MonorepoCli, 'stderr'> & { readonly options: Pick<CliOptions, 'all'> },
): string[] | undefined {
  if (!options.all) {
    return undefined;
  }
  const cones = sharers.map(({ repoPath, preset, javaBuildTool }) =>
    gradleHeadCone(head, repoPath, { preset, buildTool: javaBuildTool }),
  );
  for (const { note } of cones) {
    if (note !== undefined) {
      stderr.write(`nitpicker: ${note}\n`);
    }
  }
  const folders = cones.flatMap(({ cone }) => (cone === undefined ? [] : [cone]));
  return folders.length === sharers.length ? folders : undefined;
}
