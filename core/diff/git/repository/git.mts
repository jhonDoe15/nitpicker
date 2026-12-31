import { listRemotes, runGit } from './command.mts';
import { mkdtempSync, existsSync, copyFileSync, rmSync, statSync, utimesSync } from 'node:fs';
import path from 'node:path';
import { tmpdir } from 'node:os';
import { memoized } from '../../../../shared/values/caching/memoized.mts';

/** The list of folders a run does not gate, which it writes before it captures the tree. */
export const UNDECLARED_PROJECTS_FILE = 'undeclared-projects.txt';

const REV_PARSE = 'rev-parse';
const OWN_LIST = `:(top,exclude,glob)**/reports/quality/*/${UNDECLARED_PROJECTS_FILE}`;
const FIX_COPIES = ':(top,exclude,glob)**/.*.nitpicker-fix';
const REPORT_FOLDER = /(reports\/quality\/(?:diff|snapshot))\/.*$/u;
const NANOSECONDS_PER_SECOND = 1_000_000_000n;

export type ResolvedComparison = {
  readonly requestedBaseRef: string;
  readonly resolvedBaseSha: string;
  readonly mergeBaseSha: string;
  readonly headSha: string;
};

export function resolveComparison(
  repositoryRoot: string,
  requestedBaseRef: string,
): ResolvedComparison {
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

export function captureWorkingTree(repositoryRoot: string, headSha: string): string {
  const indexPath = path.resolve(repositoryRoot, gitIndex(repositoryRoot));
  const treeSha = withIndexCopy(indexPath, (environment) => {
    addAllButNewReports(repositoryRoot, environment);
    return writeTree(repositoryRoot, environment);
  });
  return commitTreeOverHead(repositoryRoot, treeSha, headSha);
}

/**
 * The report folders git does not track that an earlier run wrote into: they hold a `report.sarif`, which every
 * comparison and full run writes. A source folder that only shares the name is no report folder.
 */
export function newReportFolders(repositoryRoot: string, environment?: IndexEnvironment): string[] {
  const reports = ['diff', 'snapshot'].map(
    (kind) => `:(top,glob)**/reports/quality/${kind}/**/report.sarif`,
  );
  const listed = runGit(
    repositoryRoot,
    ['ls-files', '--others', '--exclude-standard', '-z', '--', ...reports],
    environment === undefined ? {} : { environment },
  );
  const files = listed.split('\0').filter(Boolean);
  return [...new Set(files.map((file) => file.replace(REPORT_FOLDER, '$1')))];
}

/** What an earlier run left in a report folder is not a change to check; what git tracks there still is. */
function addAllButNewReports(repositoryRoot: string, environment: IndexEnvironment): void {
  runGit(repositoryRoot, ['add', '--update', '--', ':/'], { environment });
  const reports = newReportFolders(repositoryRoot, environment);
  const others = reports.map((folder) => `:(top,exclude,literal)${folder}`);
  runGit(repositoryRoot, ['add', '--all', '--', ':/', OWN_LIST, FIX_COPIES, ...others], {
    environment,
  });
}

/** The tree of an index. Git may lock an index to write its tree, so the projects of a run each use a copy. */
export function indexTree(repositoryRoot: string, indexFile = gitIndex(repositoryRoot)): string {
  return withIndexCopy(path.resolve(repositoryRoot, indexFile), (environment) =>
    writeTree(repositoryRoot, environment),
  );
}

type IndexEnvironment = { readonly GIT_INDEX_FILE: string };

function gitIndex(repositoryRoot: string): string {
  return runGit(repositoryRoot, [REV_PARSE, '--git-path', 'index']).trim();
}

function writeTree(repositoryRoot: string, environment: IndexEnvironment): string {
  return runGit(repositoryRoot, ['write-tree'], { environment }).trim();
}

function withIndexCopy(indexPath: string, read: (environment: IndexEnvironment) => string): string {
  const temporaryRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-index-'));
  try {
    const copy = path.join(temporaryRoot, 'index');
    if (existsSync(indexPath)) {
      const { atimeNs, mtimeNs } = statSync(indexPath, { bigint: true });
      copyFileSync(indexPath, copy);
      utimesSync(copy, wholeSeconds(atimeNs), wholeSeconds(mtimeNs));
    }
    return read({ GIT_INDEX_FILE: copy });
  } finally {
    rmSync(temporaryRoot, { recursive: true, force: true });
  }
}

export function commitTreeOverHead(
  repositoryRoot: string,
  treeSha: string,
  headSha: string,
): string {
  if (treeSha === treeOfCommit(repositoryRoot, headSha)) {
    return headSha;
  }
  return runGit(
    repositoryRoot,
    ['commit-tree', treeSha, '-p', headSha, '-m', 'nitpicker working tree'],
    { environment: CAPTURE_IDENTITY },
  ).trim();
}

export function hasSameTree(repositoryRoot: string, leftSha: string, rightSha: string): boolean {
  return treeOfCommit(repositoryRoot, leftSha) === treeOfCommit(repositoryRoot, rightSha);
}

const treeOf = memoized((key: string): string => {
  const [repositoryRoot = '', commitSha = ''] = key.split('\0');
  return runGit(repositoryRoot, [REV_PARSE, `${commitSha}^{tree}`]).trim();
});

/** The tree of a commit given as a full id, asked once per process: every project of a run asks. */
export function treeOfCommit(repositoryRoot: string, commitSha: string): string {
  return treeOf([repositoryRoot, commitSha].join('\0'));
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
