import path from 'node:path';
import {
  isSparseWorktree,
  withNamedTemporaryWorktreeAsync,
} from '../../diff/git/repository/worktree.mts';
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
  readonly build: HeadBuild;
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

async function firstRun(
  { repositoryRoot, relativeProjectPath, snapshot, sharedHead, build }: HeadCheckout,
  inSnapshot: InSnapshot,
): Promise<CheckedOutReport> {
  if (sharedHead !== undefined) {
    return {
      report: await inSnapshot(sharedHead.root, sharedHead),
      sparse: isSparseWorktree(sharedHead.root),
    };
  }
  const head = { repositoryRoot, commitSha: snapshot.commitSha };
  const { cone, note } = gradleHeadCone(head, posixFolder(relativeProjectPath), build);
  if (note !== undefined) {
    snapshot.warn(note);
  }
  const request = { ...snapshot, cone: cone === undefined ? undefined : [cone] };
  return await withNamedTemporaryWorktreeAsync(repositoryRoot, request, async (root) => ({
    report: await inSnapshot(root, undefined),
    sparse: isSparseWorktree(root),
  }));
}

/**
 * Runs the analyzers in the head checkout, sparse when the build allows it, and once more in a
 * full checkout when a tool stopped on a missing path (a compiler error is not one), since the
 * sparse checkout may have left out a file the build reads.
 */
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
  return await withNamedTemporaryWorktreeAsync(checkout.repositoryRoot, checkout.snapshot, (root) =>
    inSnapshot(root, undefined),
  );
}
