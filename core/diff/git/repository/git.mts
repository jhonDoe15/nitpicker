import { listRemotes, runGit } from './command.mts';
import { fieldOf, messageOf } from '../../../../shared/values/readers.mts';
import { mkdtempSync, copyFileSync, rmSync, statSync, utimesSync } from 'node:fs';
import path from 'node:path';
import { tmpdir } from 'node:os';

const REV_PARSE = 'rev-parse';
const NO_SPLIT_INDEX = ['-c', 'core.splitIndex=false'] as const;
const NANOSECONDS_PER_SECOND = 1_000_000_000n;

export type Comparison = {
  readonly requestedBaseRef: string;
  readonly resolvedBaseSha: string;
  readonly mergeBaseSha: string;
  readonly headSha: string;
};

export function resolveComparison(repositoryRoot: string, requestedBaseRef: string): Comparison {
  let resolvedBase: string;
  try {
    resolvedBase = runGit(repositoryRoot, [
      REV_PARSE,
      '--verify',
      '--end-of-options',
      `${requestedBaseRef}^{commit}`,
    ]).trim();
  } catch (error) {
    const advice = fetchAdvice(repositoryRoot, requestedBaseRef);
    throw new Error(`Cannot resolve base ref "${requestedBaseRef}". ${advice}`, { cause: error });
  }

  const headSha = runGit(repositoryRoot, [REV_PARSE, 'HEAD^{commit}']).trim();
  try {
    const mergeBaseSha = runGit(repositoryRoot, ['merge-base', headSha, resolvedBase]).trim();
    return { requestedBaseRef, resolvedBaseSha: resolvedBase, mergeBaseSha, headSha };
  } catch (error) {
    const advice = fetchAdvice(repositoryRoot, requestedBaseRef);
    throw new Error(`Cannot find a merge base between HEAD and "${requestedBaseRef}". ${advice}`, {
      cause: error,
    });
  }
}

export class IndexCopyError extends Error {
  readonly path: string;

  constructor(indexPath: string, cause: unknown) {
    super(`Cannot copy git index ${indexPath}: ${messageOf(cause)}`, { cause });
    this.name = 'IndexCopyError';
    this.path = indexPath;
  }
}

function copyIndex(indexPath: string, temporaryIndexPath: string): void {
  try {
    const { atimeNs, mtimeNs } = statSync(indexPath, { bigint: true });
    copyFileSync(indexPath, temporaryIndexPath);
    utimesSync(temporaryIndexPath, wholeSeconds(atimeNs), wholeSeconds(mtimeNs));
  } catch (error) {
    if (fieldOf(error, 'code') === 'ENOENT') {
      return;
    }
    throw new IndexCopyError(indexPath, error);
  }
}

export function withCopiedIndex<Result>(
  repositoryRoot: string,
  indexFile: string | undefined,
  run: (runIndexGit: (args: readonly string[]) => string, temporaryIndexPath: string) => Result,
): Result {
  const indexPath = path.resolve(
    repositoryRoot,
    indexFile ?? runGit(repositoryRoot, [REV_PARSE, '--git-path', 'index']).trim(),
  );
  const temporaryRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-index-'));
  try {
    const temporaryIndexPath = path.join(temporaryRoot, 'index');
    copyIndex(indexPath, temporaryIndexPath);
    const environment = { GIT_INDEX_FILE: temporaryIndexPath };
    return run(
      (args) => runGit(repositoryRoot, [...NO_SPLIT_INDEX, ...args], { environment }),
      temporaryIndexPath,
    );
  } finally {
    rmSync(temporaryRoot, { recursive: true, force: true });
  }
}

export function captureWorkingTree(repositoryRoot: string, headSha: string): string {
  return withCopiedIndex(repositoryRoot, undefined, (runIndexGit) => {
    runIndexGit(['add', '--all', '--', ':/']);
    const treeSha = runIndexGit(['write-tree']).trim();
    return commitTreeOverHead(repositoryRoot, treeSha, headSha);
  });
}

export function commitTreeOverHead(
  repositoryRoot: string,
  treeSha: string,
  headSha: string,
): string {
  if (treeSha === runGit(repositoryRoot, [REV_PARSE, `${headSha}^{tree}`]).trim()) {
    return headSha;
  }
  return runGit(
    repositoryRoot,
    ['commit-tree', treeSha, '-p', headSha, '-m', 'nitpicker working tree'],
    { environment: CAPTURE_IDENTITY },
  ).trim();
}

export function hasSameTree(repositoryRoot: string, leftSha: string, rightSha: string): boolean {
  const [leftTree, rightTree] = runGit(repositoryRoot, [
    REV_PARSE,
    `${leftSha}^{tree}`,
    `${rightSha}^{tree}`,
  ])
    .trim()
    .split('\n');
  return leftTree === rightTree;
}

function wholeSeconds(nanoseconds: bigint): number {
  return Number(nanoseconds / NANOSECONDS_PER_SECOND);
}

const CAPTURE_IDENTITY = {
  GIT_AUTHOR_NAME: 'nitpicker',
  GIT_AUTHOR_EMAIL: 'nitpicker@localhost',
  GIT_AUTHOR_DATE: '1970-01-01T00:00:00Z',
  GIT_COMMITTER_NAME: 'nitpicker',
  GIT_COMMITTER_EMAIL: 'nitpicker@localhost',
  GIT_COMMITTER_DATE: '1970-01-01T00:00:00Z',
};

function fetchAdvice(repositoryRoot: string, requestedBaseRef: string): string {
  const remotes = listRemotes(repositoryRoot);
  const separator = requestedBaseRef.indexOf('/');
  const requestedRemote = separator === -1 ? undefined : requestedBaseRef.slice(0, separator);
  const remote =
    requestedRemote !== undefined && remotes.includes(requestedRemote) ? requestedRemote : 'origin';
  if (!remotes.includes(remote)) {
    return missingRemoteAdvice(remotes, requestedRemote);
  }
  const remoteBranch =
    requestedRemote === remote ? requestedBaseRef.slice(separator + 1) : requestedBaseRef;
  const isShallow =
    runGit(repositoryRoot, [REV_PARSE, '--is-shallow-repository']).trim() === 'true';
  const fetchCommand = isShallow
    ? `git fetch --unshallow ${shellQuote(remote)} ${shellQuote(remoteBranch)}`
    : `git fetch ${shellQuote(remote)} ${shellQuote(remoteBranch)}`;
  return `Run \`${fetchCommand}\` and retry.`;
}

function missingRemoteAdvice(
  remotes: readonly string[],
  requestedRemote: string | undefined,
): string {
  if (remotes.length === 0) {
    return [
      'The repository has no remote to fetch it from:',
      'pass a local branch, tag or commit that HEAD shares history with.',
    ].join(' ');
  }
  const named =
    requestedRemote === undefined || requestedRemote === 'origin'
      ? '"origin"'
      : `"${requestedRemote}" or "origin"`;
  const listed = remotes.join(', ');
  return `No remote is named ${named} (remotes: ${listed}). Fetch the branch from one and retry.`;
}

function shellQuote(value: string): string {
  return `'${value.replaceAll("'", "'\\''")}'`;
}
