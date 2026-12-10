import { readdirSync } from 'node:fs';
import path from 'node:path';

const REPOSITORY_MARKER = '.git';
const ROOT_DIRECTORY = '.';

type Children = { readonly names: string[] } | { readonly kind: 'unreadable' };

export type FolderWalk = {
  readonly top: string;
  readonly isSkipped: (relative: string) => boolean;
};

function childFolders(absolute: string): Children {
  try {
    const entries = readdirSync(absolute, { withFileTypes: true });
    return { names: entries.filter((entry) => entry.isDirectory()).map(({ name }) => name) };
  } catch {
    return { kind: 'unreadable' };
  }
}

function namesOf(children: Children): string[] {
  return 'names' in children ? children.names : [];
}

function foldersIn({ top, isSkipped }: FolderWalk, folder: string): string[] {
  const absolute = path.join(top, ...folder.split('/'));
  return namesOf(childFolders(absolute))
    .filter((name) => name !== REPOSITORY_MARKER)
    .map((name) => (folder === ROOT_DIRECTORY ? name : `${folder}/${name}`))
    .filter((relative) => !isSkipped(relative));
}

export function foldersUnder(walk: FolderWalk, start: string): string[] {
  const found = [start];
  for (const folder of found) {
    for (const child of foldersIn(walk, folder)) {
      found.push(child);
    }
  }
  return found;
}
