import type { CacheStore } from '../../cache/cache-stores.mts';
import type { Scope } from '../../../scope/scope-findings.mts';
import type { ProfiledAnalyzer } from '../../../../shared/values/analyzers.mts';

export type CaptureHead = (repositoryRoot: string, headSha: string) => unknown;

export type SharedWorktree = {
  readonly root: string;
  readonly repositoryRoot: string;
  readonly commitSha: string;
  readonly lockPath: string;
  /** The run stamp's digest of the working tree, when the checkout was captured from it. */
  readonly workingTree?: string | undefined;
};

export type RunSettings = {
  readonly repositoryRoot: string;
  readonly projectRelativePath: string;
  readonly headProjectRoot: string;
  readonly analyzers: readonly ProfiledAnalyzer[];
  readonly quick?: unknown;
  readonly cacheStore?: CacheStore | undefined;
  readonly configOverrides: unknown;
  readonly headPolicy: unknown;
  readonly progress?: { readonly write: (text: string) => unknown } | undefined;
  readonly scope?: Scope | undefined;
  readonly outputRoot: string;
  readonly runTasks?: unknown;
  readonly sharedBaseWorktree?: SharedWorktree | undefined;
  readonly sharedHeadWorktree?: SharedWorktree | undefined;
  readonly environment?: NodeJS.ProcessEnv | undefined;
};

export type SnapshotRoots = {
  readonly baseProjectRoot: string;
  readonly headSnapshotRoot: string;
  readonly sharedBase?: SharedWorktree | undefined;
  readonly sharedHead?: SharedWorktree | undefined;
};

export type SkipPlan = {
  readonly skipped: readonly string[];
  readonly affected: readonly unknown[];
};
