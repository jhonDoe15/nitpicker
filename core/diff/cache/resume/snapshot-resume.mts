import path from 'node:path';
import { type CacheStore, resolveCacheStore } from '../cache-stores.mts';
import { createFindingsCache, type FindingsCache } from '../findings-cache.mts';
import { runBaseWithCache } from '../entries/run-with-cache.mts';
import { createResumeCache, finishResume } from './resume-cache.mts';
import { cachedLine, resumedLine } from '../../execution/progress.mts';
import {
  type AnalyzerRequest,
  type AnalyzerRun,
  runAnalyzers,
} from '../../execution/run-analyzers.mts';
import { runGit } from '../../git/repository/command.mts';
import { CHANGE_HISTORY_TOOL } from '../../../../shared/project-rules/hygiene-rules.mts';
import { fieldOf, listOf } from '../../../../shared/values/readers.mts';

export type SnapshotResume =
  | {
      readonly kind: 'persistent';
      readonly cache: FindingsCache;
      readonly directory: string | undefined;
      readonly report: (line: string) => unknown;
    }
  | {
      readonly kind?: 'resume';
      readonly cache: FindingsCache;
      readonly directory: string;
      readonly report: (line: string) => unknown;
    };

type ResumeRequest = {
  readonly options: { readonly cache: boolean };
  readonly currentProjectRoot: string;
  readonly environment: NodeJS.ProcessEnv;
  readonly repositoryRoot: string;
  readonly relativeProjectPath: string;
  readonly headSha: string;
  readonly capturedSha: string;
  readonly sparse?: boolean | undefined;
  readonly quick?: unknown;
  readonly configOverrides?: readonly string[] | undefined;
  readonly headPolicy: unknown;
  readonly scope: unknown;
  readonly labels?: unknown;
  readonly analyzers: readonly unknown[];
  readonly stderr: { readonly write: (line: string) => unknown };
  readonly progress?: { readonly write: (line: string) => unknown } | undefined;
};

type SnapshotKey = {
  readonly cacheStore: CacheStore;
  readonly projectRelativePath: string;
  readonly treeKey: string;
  readonly report: (line: string) => unknown;
};

function isQuick(value: unknown): boolean {
  return Boolean(value);
}

function cacheStoreOf({ options, currentProjectRoot, environment, stderr }: ResumeRequest) {
  if (!options.cache) {
    return undefined;
  }
  const { store, warnings } = resolveCacheStore({
    projectRoot: currentProjectRoot,
    environment,
  });
  for (const warning of warnings) {
    stderr.write(`nitpicker: ${warning}\n`);
  }
  return store;
}

function findingsCacheFor(
  request: ResumeRequest,
  key: SnapshotKey,
  mergeBaseSha: string,
): FindingsCache {
  return createFindingsCache({
    store: key.cacheStore,
    directory: undefined,
    mergeBaseSha,
    projectRelativePath: key.projectRelativePath,
    configOverrides: listOf(request.configOverrides),
    headPolicy: request.headPolicy,
  });
}

function withHistoryCache(treeCache: FindingsCache, historyCache: FindingsCache): FindingsCache {
  function cacheOf(analyzer: unknown): FindingsCache {
    return fieldOf(analyzer, 'name') === CHANGE_HISTORY_TOOL ? historyCache : treeCache;
  }
  return {
    read: (analyzer, resolved) => cacheOf(analyzer).read(analyzer, resolved),
    write: (analyzer, report, resolved) => cacheOf(analyzer).write(analyzer, report, resolved),
    ...(treeCache.checkpointOf === undefined
      ? {}
      : {
          checkpointOf: (analyzer, resolved) =>
            cacheOf(analyzer).checkpointOf?.(analyzer, resolved),
          recover: (analyzer, resolved) => cacheOf(analyzer).recover?.(analyzer, resolved),
        }),
  };
}

function quickHeadCache(request: ResumeRequest, key: SnapshotKey): SnapshotResume {
  const treeCache = findingsCacheFor(request, key, key.treeKey);
  const hasHistory = request.analyzers.some(
    (analyzer) => fieldOf(analyzer, 'name') === CHANGE_HISTORY_TOOL,
  );
  const historyKey = `${request.headSha}:${key.treeKey}`;
  const cache = hasHistory
    ? withHistoryCache(treeCache, findingsCacheFor(request, key, historyKey))
    : treeCache;
  return { kind: 'persistent', cache, directory: key.cacheStore.directory, report: key.report };
}

function snapshotKey(request: ResumeRequest, cacheStore: CacheStore): SnapshotKey {
  const treeSha = runGit(request.repositoryRoot, ['rev-parse', `${request.capturedSha}^{tree}`]);
  const progress = request.progress ?? request.stderr;
  const sparseSuffix = request.sparse === true ? ':sparse' : '';
  return {
    cacheStore,
    projectRelativePath: request.relativeProjectPath.split(path.sep).join('/') || '.',
    treeKey: `snapshot-tree:${treeSha.trim()}${sparseSuffix}`,
    report: (line: string) => progress.write(line),
  };
}

export function snapshotResume(request: ResumeRequest): SnapshotResume | undefined {
  const cacheStore = cacheStoreOf(request);
  if (cacheStore === undefined) {
    return undefined;
  }
  const key = snapshotKey(request, cacheStore);
  if (isQuick(request.quick)) {
    return quickHeadCache(request, key);
  }
  const resume = createResumeCache({
    cacheStore: key.cacheStore,
    kind: 'snapshot',
    projectRelativePath: key.projectRelativePath,
    treeKey: key.treeKey,
    analyzers: request.analyzers,
    configOverrides: [
      ...listOf(request.configOverrides),
      { mutationScope: fieldOf(request.scope, 'paths'), labels: request.labels },
    ],
    headPolicy: request.headPolicy,
  });
  return resume === undefined ? undefined : { kind: 'resume', ...resume, report: key.report };
}

export function finishSnapshotResume(resume: unknown, toolErrors: readonly unknown[]): void {
  if (!isResume(resume) || resume.kind === 'persistent') {
    return;
  }
  finishResume(resume.directory, toolErrors);
}

function isResume(value: unknown): value is SnapshotResume {
  if (fieldOf(value, 'cache') === undefined || typeof fieldOf(value, 'report') !== 'function') {
    return false;
  }
  return fieldOf(value, 'kind') === 'persistent' || typeof fieldOf(value, 'directory') === 'string';
}

function cachedProgressLine(resume: SnapshotResume, count: number): string {
  return resume.kind === 'persistent'
    ? cachedLine({ label: 'head', count, directory: resume.directory })
    : resumedLine({ label: 'head', count, directory: resume.directory });
}

export async function resumedAnalyzerRun(
  resume: unknown,
  request: AnalyzerRequest,
): Promise<AnalyzerRun> {
  if (!isResume(resume)) {
    return await runAnalyzers(request);
  }
  const result = await runBaseWithCache({
    cache: resume.cache,
    analyzers: request.analyzers,
    run: (analyzers, checkpoints) => runAnalyzers({ ...request, analyzers, checkpoints }),
    onCached: (count) => resume.report(cachedProgressLine(resume, count)),
    resolveContext: { liveProjectRoot: request.liveProjectRoot, policyRoot: request.policyRoot },
  });
  return {
    reports: result.reports,
    timings: new Map(result.timings),
    toolErrors: [...result.toolErrors],
    skipped: 'skipped' in result ? result.skipped : new Map<string, unknown>(),
    metadata: result.metadata,
  };
}
