import type { Dirent } from 'node:fs';
import type { ReadFolders, TreeListing } from '../project-files-types.mts';
import { loadTree, trackedKinds } from '../repository-listing.mts';
import { REPOSITORY_MARKER } from '../tree-walk.mts';

const ROOT_DIRECTORY = '.';

function kindOf(entry: Dirent): string {
  if (entry.isFile()) {
    return 'file';
  }
  return entry.isSymbolicLink() ? 'link' : 'other';
}

function filesOf([folder, entries]: readonly [string, readonly Dirent[]]): [string, string][] {
  const prefix = folder === ROOT_DIRECTORY ? '' : `${folder}/`;
  return entries
    .filter(
      (entry) => !(entry.isDirectory() || (prefix === '' && entry.name === REPOSITORY_MARKER)),
    )
    .map((entry) => [`${prefix}${entry.name}`, kindOf(entry)]);
}

function holdsWhatIsTracked(top: string, walked: ReadFolders): boolean {
  const tracked = trackedKinds(top);
  const onDisk = [...walked].flatMap(filesOf);
  return (
    tracked?.size === onDisk.length && onDisk.every(([file, kind]) => tracked.get(file) === kind)
  );
}

/**
 * The files of a checkout that holds what git tracks and nothing else, told from the folders alone. Git would compare
 * every file with its index to say the same. `undefined` for any other tree: with a file that a hook wrote, with
 * submodules, or a sparse one.
 */
export function trackedTree(top: string, walked?: ReadFolders): TreeListing | undefined {
  return walked !== undefined && holdsWhatIsTracked(top, walked)
    ? loadTree(top, walked, true)
    : undefined;
}
