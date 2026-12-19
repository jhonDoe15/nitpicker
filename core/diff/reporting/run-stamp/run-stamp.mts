import { createHash } from 'node:crypto';
import { lstatSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { runGit } from '../../git/repository/command.mts';
import { isStrictlyInside } from '../../../../shared/filesystem.mts';
import { fieldOf, parseJson } from '../../../../shared/values/readers.mts';

export const RUN_WORKING_TREE_VARIABLE = 'NITPICKER_RUN_WORKING_TREE';

const MAX_HASHED_BYTES = 1024 * 1024;
const DEFAULT_OUTPUT_PARENT = 'reports/quality';

type Fingerprint = { readonly kind: string; readonly value: string };

type DigestResult =
  | { readonly kind: 'digest'; readonly value: string }
  | { readonly kind: 'unavailable'; readonly reason: string };

const strictlyInside: (parent: string, child: string) => boolean = isStrictlyInside;

function repositoryFolders(repositoryRoot: string, folders: readonly string[]): string[] {
  return folders
    .filter((directory) => strictlyInside(repositoryRoot, directory))
    .map((directory) => path.relative(repositoryRoot, directory).split(path.sep).join('/'));
}

export function outputFolders(projectRoot: string, outputRoot: string): string[] {
  return [path.resolve(projectRoot, outputRoot), path.resolve(projectRoot, DEFAULT_OUTPUT_PARENT)];
}

function isExcluded(file: string, exclusions: readonly string[]): boolean {
  const name = file.replace(/\/$/u, '');
  return exclusions.some((skipped) => name === skipped || name.startsWith(`${skipped}/`));
}

function untrackedFiles(repositoryRoot: string, exclusions: readonly string[]): string[] {
  return runGit(repositoryRoot, ['ls-files', '--others', '--exclude-standard', '-z'])
    .split('\0')
    .filter((file) => file !== '' && !isExcluded(file, exclusions));
}

function fingerprint(repositoryRoot: string, file: string): Fingerprint {
  const full = path.resolve(repositoryRoot, file);
  const relative = path.relative(repositoryRoot, full);
  if (relative === '' || relative.startsWith('..') || path.isAbsolute(relative)) {
    return { kind: 'outside', value: '' };
  }
  try {
    const stat = lstatSync(full);
    if (stat.isFile() && stat.size <= MAX_HASHED_BYTES) {
      return {
        kind: 'content',
        value: createHash('sha256').update(readFileSync(full)).digest('hex'),
      };
    }
    return { kind: 'stat', value: `${String(stat.size)}:${String(stat.mtimeMs)}` };
  } catch (error) {
    return { kind: 'unreadable', value: error instanceof Error ? error.name : '' };
  }
}

export function repositoryRootOf(directory: string): string {
  return runGit(directory, ['rev-parse', '--show-toplevel']).trim();
}

export function repositoryDigest(repositoryRoot: string, skipped: readonly string[]): string {
  const exclusions = repositoryFolders(repositoryRoot, skipped);
  const hash = createHash('sha256');
  hash.update(runGit(repositoryRoot, ['rev-parse', 'HEAD']));
  hash.update(
    runGit(repositoryRoot, [
      'diff',
      'HEAD',
      '--no-ext-diff',
      '--',
      '.',
      ...exclusions.map((excluded) => `:(exclude)${excluded}`),
    ]),
  );
  for (const file of untrackedFiles(repositoryRoot, exclusions)) {
    const { kind, value } = fingerprint(repositoryRoot, file);
    hash.update(`\0${file}\0${kind}:${value}`);
  }
  return hash.digest('hex');
}

function computeDigest(projectRoot: string, outputRoot: string): string {
  return repositoryDigest(repositoryRootOf(projectRoot), outputFolders(projectRoot, outputRoot));
}

function attempted(compute: () => string | undefined): DigestResult {
  try {
    const value = compute();
    return value === undefined
      ? { kind: 'unavailable', reason: 'no digest of this repository was shared' }
      : { kind: 'digest', value };
  } catch (error) {
    return { kind: 'unavailable', reason: error instanceof Error ? error.message : String(error) };
  }
}

function sharedDigest(projectRoot: string, shared: string): string | undefined {
  const record = parseJson(shared);
  const digest = fieldOf(record, 'digest');
  return typeof digest === 'string' &&
    fieldOf(record, 'repositoryRoot') === repositoryRootOf(projectRoot)
    ? digest
    : undefined;
}

function runDigest(projectRoot: string): DigestResult {
  const shared = process.env[RUN_WORKING_TREE_VARIABLE] ?? '';
  return attempted(() => (shared === '' ? undefined : sharedDigest(projectRoot, shared)));
}

export function runWorkingTreeValue(root: string, skipped: readonly string[]): DigestResult {
  return attempted(() => {
    const repositoryRoot = repositoryRootOf(root);
    return JSON.stringify({ repositoryRoot, digest: repositoryDigest(repositoryRoot, skipped) });
  });
}

export function workingTreeDigest(projectRoot: string, outputRoot: string): DigestResult {
  return attempted(() => computeDigest(projectRoot, outputRoot));
}

export function runStamp({
  projectRoot,
  outputRoot,
  now = new Date(),
}: {
  readonly projectRoot: string;
  readonly outputRoot: string;
  readonly now?: Date;
}): { readonly generatedAt: string; readonly workingTree?: string } {
  const shared = runDigest(projectRoot);
  const workingTree =
    shared.kind === 'digest' ? shared : workingTreeDigest(projectRoot, outputRoot);
  return {
    generatedAt: now.toISOString(),
    ...(workingTree.kind === 'digest' ? { workingTree: workingTree.value } : {}),
  };
}
