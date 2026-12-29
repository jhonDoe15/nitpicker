import { realpathSync } from 'node:fs';
import path from 'node:path';
import { assertHasCommit } from '../../diff/git/repository/base-ref.mts';
import { runGit } from '../../diff/git/repository/command.mts';
import { captureWorkingTree } from '../../diff/git/repository/git.mts';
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
  sparse: boolean,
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
    const sparse = isSparseWorktree(sharedHead.root);
    return { report: await inSnapshot(sharedHead.root, sharedHead, sparse), sparse };
  }
  const head = { repositoryRoot, commitSha: snapshot.commitSha };
  const { cone, note } = gradleHeadCone(head, posixFolder(relativeProjectPath), build);
  if (note !== undefined) {
    snapshot.warn(note);
  }
  const request = { ...snapshot, cone: cone === undefined ? undefined : [cone] };
  return await withNamedTemporaryWorktreeAsync(repositoryRoot, request, async (root) => {
    const sparse = isSparseWorktree(root);
    return { report: await inSnapshot(root, undefined, sparse), sparse };
  });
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
  return await withNamedTemporaryWorktreeAsync(checkout.repositoryRoot, checkout.snapshot, (root) =>
    inSnapshot(root, undefined, false),
  );
}

type Capture = (repositoryRoot: string, headSha: string) => unknown;

function isCapture(value: unknown): value is Capture {
  return typeof value === 'function';
}

export function capturedHead({
  currentProjectRoot,
  captureHead,
  warn,
}: {
  readonly currentProjectRoot: string;
  readonly captureHead?: unknown;
  readonly warn: (message: string) => void;
}) {
  const repositoryRoot = realpathSync(
    runGit(currentProjectRoot, ['rev-parse', '--show-toplevel']).trim(),
  );
  const relativeProjectPath = path.relative(repositoryRoot, currentProjectRoot) || '.';
  assertHasCommit(repositoryRoot);
  const headSha = runGit(repositoryRoot, ['rev-parse', 'HEAD^{commit}']).trim();
  const capture = isCapture(captureHead) ? captureHead : captureWorkingTree;
  const capturedSha = capture(repositoryRoot, headSha);
  return {
    repositoryRoot,
    relativeProjectPath,
    headSha,
    capturedSha,
    snapshot: { commitSha: textOf(capturedSha), directoryName: 'head', warn },
  };
}
