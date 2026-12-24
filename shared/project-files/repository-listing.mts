import { existsSync, lstatSync, type Stats } from 'node:fs';
import path from 'node:path';
import { isAbsent } from '../filesystem.mts';
import { neutralGit } from './git-command.mts';
import { hasRepositoryMarker, inheritedRule, posixRelative } from './tree-walk.mts';
import { byText } from '../text-order/by-text.mts';
import type { GitResult, ListedEntry, TreeListing } from './project-files-types.mts';
import { isRunFile } from './folders/entry-digests.mts';

const SUBMODULES_FILE = '.gitmodules';
const LIST_FILES = 'ls-files';
const SUBMODULE_PATHS = String.raw`^submodule\..*\.path$`;
const NO_MATCH = 1;
const FATAL = 128;
const GIT_PATHS = ['index', 'info/exclude'];
const CHECKED = 'checked';
const STAGED_KINDS = new Map<string, string>([
  ['120000', 'link'],
  ['160000', 'submodule'],
]);
const LISTED_KINDS = new Set<string | undefined>(['file', 'link']);

function nullSeparated(stdout: string): string[] {
  return stdout.split('\0').filter(Boolean);
}

function nullSeparatedOutput(result: GitResult | undefined): string[] {
  return [result?.stdout].filter((stdout) => stdout !== undefined).flatMap(nullSeparated);
}

function registeredSubmodules(directory: string): string[] {
  if (!existsSync(path.join(directory, SUBMODULES_FILE))) {
    return [];
  }
  const listed = neutralGit(
    directory,
    ['config', '--file', SUBMODULES_FILE, '--null', '--get-regexp', SUBMODULE_PATHS],
    { accepted: [0, NO_MATCH] },
  );
  return nullSeparatedOutput(listed)
    .map((entry) => entry.slice(entry.indexOf('\n') + 1))
    .map((submodule) => path.join(directory, ...submodule.split('/')))
    .filter((absolute) => hasRepositoryMarker(absolute));
}

function stagedKinds(stdout: string): Map<string, string> {
  const kinds = new Map<string, string>();
  for (const entry of nullSeparated(stdout)) {
    const file = entry.slice(entry.indexOf('\t') + 1);
    const mode = entry.slice(0, entry.indexOf(' '));
    if (!kinds.has(file)) {
      kinds.set(file, STAGED_KINDS.get(mode) ?? 'file');
    }
  }
  return kinds;
}

function ownEntries(
  directory: string,
  pathspecs: readonly string[] = [],
): [string, string][] | undefined {
  const staged = neutralGit(directory, [LIST_FILES, '-z', '--stage', '--', ...pathspecs]);
  if (staged === undefined) {
    return undefined;
  }
  const changed = neutralGit(directory, [
    LIST_FILES,
    '-z',
    '--modified',
    '--others',
    '--exclude-standard',
    '--',
    ...pathspecs,
  ]);
  const kinds = stagedKinds(staged.stdout);
  for (const file of nullSeparatedOutput(changed)) {
    kinds.set(file, CHECKED);
  }
  const isNested = inheritedRule((relative) =>
    hasRepositoryMarker(path.join(directory, ...relative.split('/'))),
  );
  return [...kinds].filter(([file]) => !(file.endsWith('/') || isNested(path.posix.dirname(file))));
}

function statsOf(file: string): Stats | undefined {
  try {
    return lstatSync(file);
  } catch (error) {
    if (isAbsent(error)) {
      return undefined;
    }
    throw error;
  }
}

function kindOf(file: string): string | undefined {
  const stats = statsOf(file);
  if (stats?.isFile() === true) {
    return 'file';
  }
  return stats?.isSymbolicLink() === true ? 'link' : undefined;
}

function linesOf(stdout: string): string[] {
  return stdout.split('\n').filter(Boolean);
}

function gitPathsOf(top: string): string[] | undefined {
  const probed = neutralGit(top, [
    'rev-parse',
    ...GIT_PATHS.flatMap((gitPath) => ['--git-path', gitPath]),
  ]);
  return probed === undefined
    ? undefined
    : linesOf(probed.stdout).map((file) => path.resolve(top, file));
}

function presentEntries(
  top: string,
  prefix: string,
  entries: readonly (readonly [string, string])[],
): ListedEntry[] {
  return entries
    .map(([entry, staged]) => {
      const file = `${prefix}${entry}`;
      const kind = staged === CHECKED ? kindOf(path.join(top, ...file.split('/'))) : staged;
      return { file, kind };
    })
    .filter(({ file, kind }) => LISTED_KINDS.has(kind) && !isRunFile(file));
}

function withoutListedContent(entries: readonly string[]): string[] {
  const sorted = entries.toSorted(byText);
  return sorted.filter(
    (entry, index) => entry.endsWith('/') && sorted[index + 1]?.startsWith(entry) !== true,
  );
}

function folderPathspecs(folders: readonly string[]): string[] {
  return folders.map((folder) => `:(literal)${folder}/`);
}

const LIST_IGNORED = [
  LIST_FILES,
  '-z',
  '--others',
  '--ignored',
  '--exclude-standard',
  '--directory',
  '--',
];

function foldersOfListing(listed: GitResult | undefined): string[] | undefined {
  return listed === undefined
    ? undefined
    : withoutListedContent(nullSeparated(listed.stdout)).map((entry) => entry.slice(0, -1));
}

function overlaps(folder: string, other: string): boolean {
  return `${folder}/`.startsWith(`${other}/`) || other.startsWith(`${folder}/`);
}

function allIgnoredFolders(top: string): string[] | undefined {
  return foldersOfListing(neutralGit(top, LIST_IGNORED));
}

export function ignoredFolders(top: string, folders?: readonly string[]): string[] | undefined {
  if (folders === undefined) {
    return allIgnoredFolders(top);
  }
  const listed = neutralGit(top, [...LIST_IGNORED, ...folderPathspecs(folders)], {
    accepted: [0, FATAL],
  });
  return listed?.status === FATAL
    ? allIgnoredFolders(top)?.filter((ignored) =>
        folders.some((folder) => overlaps(ignored, folder)),
      )
    : foldersOfListing(listed);
}

export function listFolders(top: string, folders: readonly string[]): ListedEntry[] | undefined {
  const entries = ownEntries(top, folderPathspecs(folders));
  return entries === undefined ? undefined : presentEntries(top, '', entries);
}

export function loadTree(top: string): TreeListing | undefined {
  const gitPaths = gitPathsOf(top);
  if (gitPaths === undefined) {
    return undefined;
  }
  const submodules = new Set<string>();
  const present: ListedEntry[][] = [];
  const pending = [{ directory: top, prefix: '' }];
  for (const { directory, prefix } of pending) {
    present.push(presentEntries(top, prefix, ownEntries(directory) ?? []));
    for (const submodule of registeredSubmodules(directory)) {
      submodules.add(submodule);
      pending.push({ directory: submodule, prefix: `${posixRelative(top, submodule)}/` });
    }
  }
  const entries = present.flat();
  return {
    files: entries.map(({ file }) => file).toSorted(byText),
    links: new Set(entries.filter(({ kind }) => kind === 'link').map(({ file }) => file)),
    submodules,
    gitPaths,
  };
}
