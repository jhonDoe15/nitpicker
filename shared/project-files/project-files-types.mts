import type { Dirent } from 'node:fs';

export type DirectoryEntry = { readonly name: string; isDirectory(): boolean };

export type SkipDirectory = (absolute: string, entry: DirectoryEntry) => boolean;

type OptionFlags<Name extends string> = Partial<Readonly<Record<Name, boolean | undefined>>>;

export type ListingOptions = {
  readonly skipDirectory?: SkipDirectory;
  readonly keepFile?: (relative: string) => boolean;
} & OptionFlags<'includeIgnored' | 'includeLinks'>;

export type WalkOptions = {
  readonly skipDirectory: SkipDirectory;
  readonly registered?: ReadonlySet<string> | undefined;
} & OptionFlags<'includeLinks'>;

export type ListedEntry = { readonly file: string; readonly kind: string | undefined };

export type TreeListing = {
  readonly files: string[];
  readonly links: Set<string>;
  readonly submodules: Set<string>;
  readonly gitPaths: string[];
};

/** What the walk read of each folder, by its path below the top. */
export type ReadFolders = ReadonlyMap<string, readonly Dirent[]>;

export type TreeSources = {
  /** `walked` holds the folders known to be no repository of their own. */
  readonly load: (top: string, walked?: ReadFolders) => TreeListing | undefined;
  readonly relist: (top: string, folders: readonly string[]) => ListedEntry[] | undefined;
  readonly ignored?: (top: string, folders?: readonly string[]) => string[] | undefined;
  readonly ignoredEntries?: (top: string, names: readonly string[]) => string[];
};

export type GitResult = { readonly status: number; readonly stdout: string };

export type Repository = { readonly top: string; readonly tree: TreeListing };
