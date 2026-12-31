import { AsyncLocalStorage } from 'node:async_hooks';
import { existsSync, realpathSync, statSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories } from '../filesystem.mts';
import type {
  ListingOptions,
  Repository,
  SkipDirectory,
  TreeListing,
  TreeSources,
} from './project-files-types.mts';
import { trackedTree } from './ahead/tracked-tree.mts';
import { listingsAhead } from './ahead/started-listing.mts';
import { withGitAnswers } from './git-command.mts';
import { settledTime } from './folders/entry-digests.mts';
import { cachedTree, storeFreshListing } from './listing-cache.mts';
import {
  CHECKOUT_QUERIES,
  ignoredEntries,
  ignoredFolders,
  listFolders,
  loadTree,
  TREE_QUERIES,
} from './repository-listing.mts';
import { withFrozenListings } from './scope/frozen-checks.mts';
import { WHOLE_TREE } from './scope/scoped-paths.mts';
import { filesUnderFolder } from './folders/files-under.mts';
import { writeTreeSeed, writeUnlistedSeed } from './seeded/seeded-trees.mts';
import { hasRepositoryMarker, inheritedRule, posixRelative, walkedPaths } from './tree-walk.mts';

const ROOT_DIRECTORY = '';

function repositoryTop(directory: string): string | undefined {
  return ancestorDirectories(directory).find(hasRepositoryMarker);
}

const GIT_SOURCES: TreeSources = {
  load: loadTree,
  relist: listFolders,
  ignored: ignoredFolders,
  ignoredEntries,
};

const CHECKOUT_SOURCES: TreeSources = { ...GIT_SOURCES, load: trackedTree, ignored: () => [] };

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

function folderOf(file: string): string {
  const end = file.lastIndexOf('/');
  return end === -1 ? '.' : file.slice(0, end);
}

function listedPaths(
  { top, tree }: Repository,
  directory: string,
  {
    skipDirectory,
    keepFile,
    includeLinks,
  }: {
    skipDirectory: SkipDirectory | undefined;
    keepFile: (file: string) => boolean;
    includeLinks: boolean;
  },
): string[] {
  const prefix = posixRelative(top, directory);
  const listed = prefix === ROOT_DIRECTORY ? tree.files : filesUnderFolder(tree.files, prefix);
  const kept = listed.filter((file) => includeLinks || !tree.links.has(file));
  const inside =
    prefix === ROOT_DIRECTORY ? kept : kept.map((file) => file.slice(prefix.length + 1));
  if (skipDirectory === undefined) {
    return inside.filter((file) => keepFile(file));
  }
  const start = path.join(directory, path.sep);
  const isSkipped = inheritedRule((relative) =>
    skipDirectory(start + relative.replaceAll('/', path.sep), {
      name: relative.slice(relative.lastIndexOf('/') + 1),
      isDirectory: () => true,
    }),
  );
  return inside.filter((file) => keepFile(file) && !isSkipped(folderOf(file)));
}

/** Lists a finished checkout for the run: from its folders, and with git's questions when they leave something open. */
export function listCheckoutForRun(top: string): void {
  const startedAt = settledTime(top);
  if (storeFreshListing(top, CHECKOUT_SOURCES, startedAt) === undefined) {
    storeFreshListing(top, GIT_SOURCES, startedAt);
  }
}

/**
 * `listCheckoutForRun` for a process with nothing else to do: git answers its questions side by side, and only those
 * that the folders of a finished checkout leave open.
 */
export async function listTreeForRun(top: string): Promise<void> {
  const startedAt = settledTime(top);
  const asTracked = await withGitAnswers(top, CHECKOUT_QUERIES, () =>
    storeFreshListing(top, CHECKOUT_SOURCES, startedAt),
  );
  if (asTracked === undefined) {
    await withGitAnswers(top, TREE_QUERIES, () => storeFreshListing(top, GIT_SOURCES, startedAt));
  }
}

type TreeForRun = { readonly tree: TreeListing | undefined; readonly store: () => void };

/** The files of a repository as soon as git named them. `store` stamps them for the other processes of the run. */
export async function treeForRun(top: string): Promise<TreeForRun> {
  const startedAt = settledTime(top);
  return withGitAnswers(top, TREE_QUERIES, () => {
    const tree = loadTree(top);
    const store = AsyncLocalStorage.bind(() => {
      storeFreshListing(top, { ...GIT_SOURCES, load: () => tree }, startedAt);
    });
    return { tree, store };
  });
}

/** Starts listing the repository around `directory`. The first question about its files waits for the listing. */
export function startProjectListing(directory: string): void {
  const top = repositoryTop(path.resolve(directory));
  if (top !== undefined) {
    listingsAhead.start(top);
  }
}

export function seedRepositoryTree(directory: string, file: string): Record<string, string> {
  const repository = repositoryOf(path.resolve(directory));
  return repository === undefined ? {} : writeTreeSeed(repository.top, repository.tree, file);
}

/** `seedRepositoryTree` for a folder that nobody may ask about: it is listed when a process does. */
export function seedUnlistedTree(directory: string, file: string): Record<string, string> {
  const top = repositoryTop(path.resolve(directory));
  return top === undefined ? {} : writeUnlistedSeed(top, file);
}

function filePathsIn(directory: string, options: ListingOptions): string[] {
  const {
    skipDirectory,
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
      skipDirectory: skipDirectory ?? (() => false),
      includeLinks,
      registered: repository?.tree.submodules,
    })
      .filter((file) => keepFile(file))
      .toSorted();
  }
  return listedPaths(repository, directory, { skipDirectory, keepFile, includeLinks });
}

/** The repository that holds a folder, with the files that listings give, relative to it, and its submodules. */
export function repositoryListing(
  directory: string,
): { readonly root: string; readonly files: string[]; readonly submodules: string[] } | undefined {
  const repository = repositoryOf(path.resolve(directory));
  if (repository === undefined) {
    return undefined;
  }
  const { top, tree } = repository;
  const files = tree.files.filter((file) => !tree.links.has(file));
  return { root: top, files, submodules: [...tree.submodules] };
}

export function projectFilePaths(root: string, options: ListingOptions = {}): string[] {
  return filePathsIn(path.resolve(root), options);
}

function absoluteFilesIn(directory: string, files: readonly string[]): string[] {
  const inside = path.join(directory, path.sep);
  return files.map((file) => inside + file.replaceAll('/', path.sep));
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

type FileTest = (name: string, relative: string) => boolean;

function countUnder({ top, tree }: Repository, directory: string, matches: FileTest): number {
  const folder = posixRelative(top, directory);
  const prefix = folder === ROOT_DIRECTORY ? 0 : folder.length + 1;
  const submodules = [...tree.submodules].map((submodule) => posixRelative(top, submodule));
  return tree.files.filter(
    (file) =>
      isUnder(file, folder) &&
      !submodules.some((submodule) => isUnder(file, submodule)) &&
      matches(path.posix.basename(file), file.slice(prefix)),
  ).length;
}

export function countListedFiles(root: string, matches: FileTest): number | undefined {
  const directory = realDirectory(path.resolve(root));
  const repository = repositoryAround(directory);
  return repository === undefined ? undefined : countUnder(repository, directory, matches);
}
