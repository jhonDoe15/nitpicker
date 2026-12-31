import { type Dirent, readdirSync } from 'node:fs';
import { textOf } from '../../values/readers.mts';
import type { TreeListing, TreeSources } from '../project-files-types.mts';
import { folderMarks, isRunFile, nameOfMark } from './entry-digests.mts';

const ROOT_DIRECTORY = '.';
const GIT_ENTRY = '.git';

function firstSegment(relative: string): string {
  return textOf(relative.split('/')[0]);
}

type RootKind = 'file' | 'folder' | 'link';

function listedKinds(tree: TreeListing, folders: readonly string[]): Map<string, RootKind> {
  const nested = folders.filter((folder) => folder !== ROOT_DIRECTORY);
  const parents = tree.files.filter((file) => file.includes('/')).map(firstSegment);
  const ownFiles = tree.files.filter((file) => !file.includes('/'));
  return new Map<string, RootKind>([
    ...ownFiles.map((file) => [file, tree.links.has(file) ? 'link' : 'file'] as const),
    ...[...parents, ...nested.map(firstSegment)].map((name) => [name, 'folder'] as const),
  ]);
}

function kindOf(entry: Dirent): RootKind {
  if (entry.isDirectory()) {
    return 'folder';
  }
  return entry.isSymbolicLink() ? 'link' : 'file';
}

function isSameKind(listed: RootKind, present: RootKind | undefined): boolean {
  return present === listed || (listed === 'link' && present === 'file');
}

type ListedRoot = {
  readonly tree: TreeListing;
  readonly folders: readonly string[];
  readonly rootFolders: readonly string[];
};

function hasSameFolders(
  top: string,
  listed: ReadonlyMap<string, RootKind>,
  rootFolders: readonly string[],
): boolean {
  const before = new Set(rootFolders);
  return folderMarks(top).every((mark) => before.has(mark) || !listed.has(nameOfMark(mark)));
}

/**
 * The links a folder gained at its top since it was listed, when everything else it gained is ignored; `undefined`
 * when anything else about the top changed.
 */
export function linksAddedAtRoot(
  top: string,
  { tree, folders, rootFolders }: ListedRoot,
  ignoredEntries: TreeSources['ignoredEntries'],
): string[] | undefined {
  const entries = readdirSync(top, { withFileTypes: true });
  const present = new Map(entries.map((entry) => [entry.name, kindOf(entry)]));
  const listed = listedKinds(tree, folders);
  if (
    !present.has(GIT_ENTRY) ||
    [...listed].some(([name, kind]) => !isSameKind(kind, present.get(name))) ||
    !hasSameFolders(top, listed, rootFolders)
  ) {
    return undefined;
  }
  const added = [...present.keys()].filter(
    (name) => name !== GIT_ENTRY && !listed.has(name) && !isRunFile(name),
  );
  const ignored = new Set(added.length === 0 ? [] : ignoredEntries?.(top, added));
  const kept = added.filter((name) => !ignored.has(name));
  return kept.every((name) => present.get(name) === 'link') ? kept : undefined;
}
