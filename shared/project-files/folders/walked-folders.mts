import { type Dirent, readdirSync } from 'node:fs';
import path from 'node:path';
import { appendAll } from '../../lists/lists.mts';
import { hasRepositoryMarker, holdsMarker, REPOSITORY_MARKER } from '../tree-walk.mts';

const ROOT_DIRECTORY = '.';

type Children = { readonly entries: Dirent[] } | { readonly kind: 'unreadable' };

/** What the walk read of each folder, by its path below the top. */
export type ReadFolders = ReadonlyMap<string, readonly Dirent[]>;

export type FolderWalk = {
  readonly top: string;
  readonly isSkipped: (relative: string) => boolean;
  readonly onRead?: (folder: string, entries: readonly Dirent[]) => void;
};

function childFolders(absolute: string): Children {
  try {
    return { entries: readdirSync(absolute, { withFileTypes: true }) };
  } catch {
    return { kind: 'unreadable' };
  }
}

function holdsRepository(absolute: string, children: Children): boolean {
  return 'entries' in children
    ? holdsMarker(absolute, children.entries)
    : hasRepositoryMarker(absolute);
}

function foldersIn(
  { isSkipped }: FolderWalk,
  folder: string,
  entries: readonly Dirent[],
): string[] {
  return entries
    .filter((entry) => entry.isDirectory() && entry.name !== REPOSITORY_MARKER)
    .map(({ name }) => (folder === ROOT_DIRECTORY ? name : `${folder}/${name}`))
    .filter((relative) => !isSkipped(relative));
}

/** The start and the folders below it, without those of a repository inside. */
export function foldersUnder(walk: FolderWalk, start: string): string[] {
  const pending = [start];
  const found: string[] = [];
  for (const folder of pending) {
    const absolute = path.join(walk.top, folder);
    const children = childFolders(absolute);
    if (folder !== start && holdsRepository(absolute, children)) {
      continue;
    }
    found.push(folder);
    if ('entries' in children) {
      walk.onRead?.(folder, children.entries);
      appendAll(pending, foldersIn(walk, folder, children.entries));
    }
  }
  return found;
}
