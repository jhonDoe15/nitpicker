import { readdirSync } from 'node:fs';
import type { TreeListing, TreeSources } from '../project-files-types.mts';

const ROOT_DIRECTORY = '.';
const GIT_ENTRY = '.git';

function firstSegment(relative: string): string {
  return relative.split('/')[0] ?? relative;
}

function listedNames(tree: TreeListing, folders: readonly string[]): Set<string> {
  const nested = folders.filter((folder) => folder !== ROOT_DIRECTORY);
  return new Set([GIT_ENTRY, ...[...tree.files, ...nested].map(firstSegment)]);
}

function isIgnoredFolder(top: string, name: string, ignored: TreeSources['ignored']): boolean {
  return ignored?.(top, name)?.includes(name) === true;
}

export function rootAddsOnlyIgnored(
  top: string,
  { tree, folders }: { readonly tree: TreeListing; readonly folders: readonly string[] },
  ignored: TreeSources['ignored'],
): boolean {
  const names = new Set(readdirSync(top));
  const listed = listedNames(tree, folders);
  if ([...listed].some((name) => !names.has(name))) {
    return false;
  }
  const added = [...names].filter((name) => !listed.has(name));
  return added.every((name) => isIgnoredFolder(top, name, ignored));
}
