import { type Dirent, readdirSync } from 'node:fs';
import { textOf } from '../../values/readers.mts';
import type { TreeListing, TreeSources } from '../project-files-types.mts';
import { folderMarks, nameOfMark } from './entry-digests.mts';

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

function isIgnoredFolder(top: string, name: string, ignored: TreeSources['ignored']): boolean {
  return ignored?.(top, [name])?.includes(name) === true;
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

export function rootAddsOnlyIgnored(
  top: string,
  { tree, folders, rootFolders }: ListedRoot,
  ignored: TreeSources['ignored'],
): boolean {
  const entries = readdirSync(top, { withFileTypes: true });
  const present = new Map(entries.map((entry) => [entry.name, kindOf(entry)]));
  const listed = listedKinds(tree, folders);
  if (
    !present.has(GIT_ENTRY) ||
    [...listed].some(([name, kind]) => !isSameKind(kind, present.get(name))) ||
    !hasSameFolders(top, listed, rootFolders)
  ) {
    return false;
  }
  const added = [...present.keys()].filter((name) => name !== GIT_ENTRY && !listed.has(name));
  return added.every((name) => isIgnoredFolder(top, name, ignored));
}
