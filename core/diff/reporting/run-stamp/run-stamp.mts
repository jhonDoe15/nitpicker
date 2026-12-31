import { createHash } from 'node:crypto';
import { lstatSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { runGit } from '../../git/repository/command.mts';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { isStrictlyInside } from '../../../../shared/filesystem.mts';
import { messageOf } from '../../../../shared/values/readers.mts';

const MAX_HASHED_BYTES = 1024 * 1024;
const DEFAULT_OUTPUT_PARENT = 'reports/quality';

type Fingerprint = { readonly kind: string; readonly value: string };

type DigestResult =
  | { readonly kind: 'digest'; readonly value: string }
  | { readonly kind: 'unavailable'; readonly reason: string };

function repositoryFolders(repositoryRoot: string, folders: readonly string[]): string[] {
  return folders
    .filter((directory) => isStrictlyInside(repositoryRoot, directory))
    .map((directory) => path.relative(repositoryRoot, directory).split(path.sep).join('/'));
}

function outputFolders(projectRoot: string, outputRoot: string): string[] {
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
  try {
    const full = insideFolder(repositoryRoot, file, 'untracked file');
    const stat = lstatSync(full);
    if (stat.isFile() && stat.size <= MAX_HASHED_BYTES) {
      return {
        kind: 'content',
        value: createHash('sha256').update(readFileSync(full)).digest('hex'),
      };
    }
    return { kind: 'stat', value: `${String(stat.size)}:${String(stat.mtimeMs)}` };
  } catch (error) {
    return { kind: 'unreadable', value: messageOf(error) };
  }
}

function repositoryRootOf(directory: string): string {
  return runGit(directory, ['rev-parse', '--show-toplevel']).trim();
}

function repositoryDigest(repositoryRoot: string, skipped: readonly string[]): string {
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
      ...exclusions.map((excluded) => `:(exclude,literal)${excluded}`),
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

function attempted(compute: () => string): DigestResult {
  try {
    return { kind: 'digest', value: compute() };
  } catch (error) {
    return { kind: 'unavailable', reason: messageOf(error) };
  }
}

/** The digest for all projects of a run, without the report folders of any of them. */
export function runWorkingTree(
  repositoryRoot: string,
  outputRoot: string,
  projectRoots: readonly string[],
): string | undefined {
  const folders = [repositoryRoot, ...projectRoots].flatMap((root) =>
    outputFolders(root, outputRoot),
  );
  const digest = attempted(() => repositoryDigest(repositoryRoot, folders));
  return digest.kind === 'digest' ? digest.value : undefined;
}

export function workingTreeDigest(projectRoot: string, outputRoot: string): DigestResult {
  return attempted(() => computeDigest(projectRoot, outputRoot));
}

/** `sharedHead` names the tree a run captured for several projects: their reports are about that one. */
export function runStamp({
  projectRoot,
  outputRoot,
  sharedHead,
  now = new Date(),
}: {
  readonly projectRoot: string;
  readonly outputRoot: string;
  readonly sharedHead?: { readonly workingTree?: string | undefined } | undefined;
  readonly now?: Date;
}): { readonly generatedAt: string; readonly workingTree?: string } {
  const workingTree = sharedHead?.workingTree ?? ownWorkingTree(projectRoot, outputRoot);
  return {
    generatedAt: now.toISOString(),
    ...(workingTree === undefined ? {} : { workingTree }),
  };
}

function ownWorkingTree(projectRoot: string, outputRoot: string): string | undefined {
  const digest = workingTreeDigest(projectRoot, outputRoot);
  return digest.kind === 'digest' ? digest.value : undefined;
}
