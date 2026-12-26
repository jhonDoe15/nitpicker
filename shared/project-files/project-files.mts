import { existsSync, realpathSync, statSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories } from '../filesystem.mts';
import type {
  ListingOptions,
  Repository,
  SkipDirectory,
  TreeSources,
} from './project-files-types.mts';
import { cachedTree, storeFreshListing } from './listing-cache.mts';
import { ignoredFolders, listFolders, loadTree } from './repository-listing.mts';
import { withFrozenListings } from './scope/frozen-checks.mts';
import { WHOLE_TREE } from './scope/scoped-paths.mts';
import { filesUnderFolder } from './folders/files-under.mts';
import { writeTreeSeed } from './seeded/seeded-trees.mts';
import { hasRepositoryMarker, inheritedRule, posixRelative, walkedPaths } from './tree-walk.mts';

const ROOT_DIRECTORY = '';

function repositoryTop(directory: string): string | undefined {
  return ancestorDirectories(directory).find(hasRepositoryMarker);
}

const GIT_SOURCES: TreeSources = { load: loadTree, relist: listFolders, ignored: ignoredFolders };

function repositoryAt(top: string, scope?: string): Repository | undefined {
  const tree = cachedTree(top, GIT_SOURCES, scope);
  return tree === undefined ? undefined : { top, tree };
}

function repositoryOf(directory: string): Repository | undefined {
  const top = repositoryTop(directory);
  return top === undefined ? undefined : repositoryAt(top);
}

function repositoryAround(directory: string): Repository | undefined {
  const top = repositoryTop(directory);
  return top === undefined
    ? undefined
    : repositoryAt(top, posixRelative(top, directory) || WHOLE_TREE);
}

function listedPaths(
  { top, tree }: Repository,
  directory: string,
  {
    skipDirectory,
    keepFile,
    includeLinks,
  }: { skipDirectory: SkipDirectory; keepFile: (file: string) => boolean; includeLinks: boolean },
): string[] {
  const prefix = posixRelative(top, directory);
  const listed = prefix === ROOT_DIRECTORY ? tree.files : filesUnderFolder(tree.files, prefix);
  const kept = listed.filter((file) => includeLinks || !tree.links.has(file));
  const inside =
    prefix === ROOT_DIRECTORY ? kept : kept.map((file) => file.slice(prefix.length + 1));
  const isSkipped = inheritedRule((relative) =>
    skipDirectory(path.join(directory, ...relative.split('/')), {
      name: path.posix.basename(relative),
      isDirectory: () => true,
    }),
  );
  return inside.filter((file) => keepFile(file) && !isSkipped(path.posix.dirname(file)));
}

export function listCheckoutForRun(top: string): void {
  storeFreshListing(top, GIT_SOURCES);
}

export function seedRepositoryTree(directory: string, file: string): Record<string, string> {
  const repository = repositoryOf(path.resolve(directory));
  return repository === undefined ? {} : writeTreeSeed(repository.top, repository.tree, file);
}

function filePathsIn(directory: string, options: ListingOptions): string[] {
  const {
    skipDirectory = () => false,
    keepFile = () => true,
    includeIgnored = false,
    includeLinks = false,
  } = options;
  if (statSync(directory, { throwIfNoEntry: false })?.isDirectory() !== true) {
    return [];
  }
  const repository = repositoryAround(directory);
  if (includeIgnored || repository === undefined) {
    return walkedPaths(directory, {
      skipDirectory,
      includeLinks,
      registered: repository?.tree.submodules,
    })
      .filter((file) => keepFile(file))
      .toSorted();
  }
  return listedPaths(repository, directory, { skipDirectory, keepFile, includeLinks });
}

export function projectFilePaths(root: string, options: ListingOptions = {}): string[] {
  return filePathsIn(path.resolve(root), options);
}

function absoluteFilesIn(directory: string, files: readonly string[]): string[] {
  return files.map((file) => path.join(directory, ...file.split('/')));
}

export function projectFilesUnder(root: string, options?: ListingOptions): string[] {
  const directory = path.resolve(root);
  return absoluteFilesIn(directory, projectFilePaths(directory, options));
}

/** `projectFilesUnder` of each root in turn, checking each folder's cached listing once for the batch. */
export function projectFilesUnderEach(
  roots: readonly string[],
  options: ListingOptions = {},
): string[] {
  return withFrozenListings(() => roots.flatMap((root) => projectFilesUnder(root, options)));
}

/**
 * `withFrozenListings` with the listing of the whole project checked first, so that folders asked
 * about one by one are not listed one by one. Outside a repository nothing is listed ahead.
 */
export function withFrozenProjectListing<T>(root: string, read: () => T): T {
  return withFrozenListings(() => {
    repositoryAround(path.resolve(root));
    return read();
  });
}

function realDirectory(directory: string): string {
  return existsSync(directory) ? realpathSync(directory) : directory;
}

function isUnder(file: string, folder: string): boolean {
  return folder === ROOT_DIRECTORY || file.startsWith(`${folder}/`);
}

function countUnder(
  { top, tree }: Repository,
  directory: string,
  matches: (name: string) => boolean,
): number {
  const folder = posixRelative(top, directory);
  const submodules = [...tree.submodules].map((submodule) => posixRelative(top, submodule));
  return tree.files.filter(
    (file) =>
      isUnder(file, folder) &&
      !submodules.some((submodule) => isUnder(file, submodule)) &&
      matches(path.posix.basename(file)),
  ).length;
}

export function countListedFiles(
  root: string,
  matches: (name: string) => boolean,
): number | undefined {
  const directory = realDirectory(path.resolve(root));
  const repository = repositoryAround(directory);
  return repository === undefined ? undefined : countUnder(repository, directory, matches);
}
