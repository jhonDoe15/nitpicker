import { type Dirent, existsSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { isAbsent } from '../filesystem.mts';
import { appendAll } from '../lists/lists.mts';
import { relativePath } from '../paths/contained-path.mts';
import { chainOf } from '../traversal.mts';
import { isRunFile } from './folders/entry-digests.mts';
import type { WalkOptions } from './project-files-types.mts';

export const REPOSITORY_MARKER = '.git';
const ROOT_DIRECTORY = '.';

export function hasRepositoryMarker(directory: string): boolean {
  return existsSync(path.join(directory, REPOSITORY_MARKER));
}

export function inheritedRule(
  ownRule: (directory: string) => boolean,
): (directory: string) => boolean {
  const known = new Map<string, boolean>([[ROOT_DIRECTORY, false]]);
  return (directory) => {
    const answered = known.get(directory);
    if (answered !== undefined) {
      return answered;
    }
    const chain = chainOf(directory, (current: string) =>
      known.has(current) ? undefined : path.posix.dirname(current),
    );
    for (const current of chain.toReversed().slice(1)) {
      known.set(current, known.get(path.posix.dirname(current)) || ownRule(current));
    }
    return known.get(directory) === true;
  };
}

export function posixRelative(from: string, to: string): string {
  return relativePath(from, to).split(path.sep).join('/');
}

export function posixRelatives(from: string, files: readonly string[]): string[] {
  return files.map((file) => posixRelative(from, file));
}

type Folder = {
  readonly absolute: string;
  readonly relative: string;
  readonly entries: readonly Dirent[];
};

function entriesBelow(absolute: string): readonly Dirent[] {
  try {
    return readdirSync(absolute, { withFileTypes: true });
  } catch (error) {
    if (isAbsent(error)) {
      return [];
    }
    throw error;
  }
}

/** Whether a folder has a repository of its own, told from its entries, which costs no further look at the disk. */
export function holdsMarker(absolute: string, entries: readonly Dirent[]): boolean {
  const marker = entries.find(({ name }) => name === REPOSITORY_MARKER);
  return marker?.isSymbolicLink() === true ? hasRepositoryMarker(absolute) : marker !== undefined;
}

function foldersBelow(folder: Folder, { skipDirectory, registered }: WalkOptions): Folder[] {
  return folder.entries.flatMap((entry) => {
    const absolute = `${folder.absolute}${entry.name}`;
    if (
      !entry.isDirectory() ||
      entry.name === REPOSITORY_MARKER ||
      isRunFile(entry.name) ||
      skipDirectory(absolute, entry)
    ) {
      return [];
    }
    const entries = entriesBelow(absolute);
    return registered?.has(absolute) === true || !holdsMarker(absolute, entries)
      ? [
          {
            absolute: `${absolute}${path.sep}`,
            relative: `${folder.relative}${entry.name}/`,
            entries,
          },
        ]
      : [];
  });
}

/** The files below `root`, a folder's own files before those of its folders, without the files of running checks. */
export function walkedPaths(root: string, options: WalkOptions): string[] {
  const top = path.join(path.resolve(root), path.sep);
  const folders: Folder[] = [
    { absolute: top, relative: '', entries: readdirSync(top, { withFileTypes: true }) },
  ];
  const files: string[] = [];
  for (const folder of folders) {
    const own = folder.entries.filter(
      (entry) =>
        entry.name !== REPOSITORY_MARKER &&
        !isRunFile(entry.name) &&
        (entry.isFile() || (options.includeLinks === true && entry.isSymbolicLink())),
    );
    appendAll(
      files,
      own.map(({ name }) => `${folder.relative}${name}`),
    );
    appendAll(folders, foldersBelow(folder, options));
  }
  return files;
}

export function touchesSubmodule(
  top: string,
  submodules: ReadonlySet<string>,
  folders: readonly string[],
): boolean {
  return folders.some((folder) => {
    const absolute = path.join(top, ...folder.split('/'));
    return [...submodules].some(
      (submodule) =>
        submodule === absolute ||
        submodule.startsWith(`${absolute}${path.sep}`) ||
        absolute.startsWith(`${submodule}${path.sep}`),
    );
  });
}
