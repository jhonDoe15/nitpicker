import path from 'node:path';
import {
  isSparseWorktree,
  withNamedTemporaryWorktreeAsync,
  type Worktree,
} from '../../diff/git/repository/worktree.mts';
import {
  withHeadWorktree,
  withReusableHeadWorktreeAsync,
} from '../../diff/git/head-checkout/reusable-checkout.mts';
import type { SharedWorktree } from '../../diff/comparison/snapshots/run-types.mts';
import type { QualitySnapshot } from '../../snapshot/run-snapshot.mts';
import { fieldOf, textOf } from '../../../shared/values/readers.mts';
import { DESCRIPTORS, type HeadBuild } from '../../languages/descriptors.mts';

const { gradleHeadCone } = DESCRIPTORS.java.discovery;

type HeadCheckout = {
  readonly repositoryRoot: string;
  readonly relativeProjectPath: string;
  readonly snapshot: {
    readonly commitSha: string;
    readonly directoryName: string;
    readonly warn: (message: string) => void;
  };
  readonly sharedHead: SharedWorktree | undefined;
  readonly prepared?: Worktree | undefined;
  readonly build: HeadBuild;
  readonly environment?: NodeJS.ProcessEnv | undefined;
};
type InSnapshot = (
  worktreeRoot: string,
  head: SharedWorktree | undefined,
) => Promise<QualitySnapshot>;
type CheckedOutReport = { readonly report: QualitySnapshot; readonly sparse: boolean };

const MISSING_FILE =
  /\b(?:does not exist|doesn't exist|No such file or directory|(?:FileNotFound|NoSuchFile)Exception)\b/u;
const NAMES_PATH = /[/\\]/u;
const COMPILER_ERROR = /: error: /u;

function isMissingPathOutsideCode(line: string): boolean {
  return MISSING_FILE.test(line) && NAMES_PATH.test(line) && !COMPILER_ERROR.test(line);
}

function stoppedOnMissingPath(report: QualitySnapshot): boolean {
  return report.toolErrors.some((error) =>
    textOf(fieldOf(error, 'message')).split('\n').some(isMissingPathOutsideCode),
  );
}

function posixFolder(relativeProjectPath: string): string {
  return relativeProjectPath.split(path.sep).join('/');
}

async function checkedOutReport(root: string, inSnapshot: InSnapshot): Promise<CheckedOutReport> {
  return {
    report: await inSnapshot(root, undefined),
    sparse: isSparseWorktree(root),
  };
}

async function firstRun(checkout: HeadCheckout, inSnapshot: InSnapshot): Promise<CheckedOutReport> {
  const { repositoryRoot, relativeProjectPath, snapshot, sharedHead, prepared } = checkout;
  if (sharedHead !== undefined) {
    return {
      report: await inSnapshot(sharedHead.root, sharedHead),
      sparse: isSparseWorktree(sharedHead.root),
    };
  }
  if (prepared !== undefined) {
    return await withHeadWorktree(
      () => prepared,
      snapshot.warn,
      (root) => checkedOutReport(root, inSnapshot),
    );
  }
  const head = { repositoryRoot, commitSha: snapshot.commitSha };
  const { cone, note } = gradleHeadCone(head, posixFolder(relativeProjectPath), checkout.build);
  if (note !== undefined) {
    snapshot.warn(note);
  }
  if (cone !== undefined) {
    return await withNamedTemporaryWorktreeAsync(
      repositoryRoot,
      { ...snapshot, cone: [cone] },
      (root) => checkedOutReport(root, inSnapshot),
    );
  }
  return await withReusableHeadWorktreeAsync(
    repositoryRoot,
    { ...snapshot, environment: checkout.environment },
    (root) => checkedOutReport(root, inSnapshot),
  );
}

export async function headReport(
  checkout: HeadCheckout,
  inSnapshot: InSnapshot,
): Promise<QualitySnapshot> {
  const { report, sparse } = await firstRun(checkout, inSnapshot);
  if (!(sparse && stoppedOnMissingPath(report))) {
    return report;
  }
  checkout.snapshot.warn(
    `a tool stopped on a missing path in the sparse head checkout of ${posixFolder(checkout.relativeProjectPath)}; ran it again in a full checkout`,
  );
  return await withReusableHeadWorktreeAsync(
    checkout.repositoryRoot,
    { ...checkout.snapshot, environment: checkout.environment },
    (root) => inSnapshot(root, undefined),
  );
}
