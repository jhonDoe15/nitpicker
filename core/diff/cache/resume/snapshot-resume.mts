import path from 'node:path';
import { resolveCacheStore } from '../cache-stores.mts';
import { runBaseWithCache } from '../entries/run-with-cache.mts';
import { type FindingsCache, createFindingsCache } from '../findings-cache.mts';
import { createResumeCache, finishResume } from './resume-cache.mts';
import { outsideTreeState } from './outside-tree.mts';
import { cachedLine, resumedLine } from '../../execution/progress.mts';
import {
  type AnalyzerRequest,
  type AnalyzerRun,
  runAnalyzers,
} from '../../execution/run-analyzers.mts';
import { runGit } from '../../git/repository/command.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';

type SnapshotResume = {
  readonly cache: FindingsCache;
  readonly resumeDirectory?: string;
  readonly onCached: (count: number) => unknown;
};

type ResumeRequest = {
  readonly options: { readonly cache: boolean };
  readonly currentProjectRoot: string;
  readonly environment: NodeJS.ProcessEnv;
  readonly repositoryRoot: string;
  readonly relativeProjectPath: string;
  readonly capturedSha: string;
  readonly quick: unknown;
  readonly configOverrides: readonly string[];
  readonly headPolicy: unknown;
  readonly scope: unknown;
  readonly labels?: unknown;
  readonly analyzers: readonly unknown[];
  readonly stderr: { readonly write: (line: string) => unknown };
};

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

export function snapshotResume(request: ResumeRequest): SnapshotResume | undefined {
  const store = cacheStoreOf(request);
  if (store === undefined) {
    return undefined;
  }
  const treeSha = runGit(request.repositoryRoot, ['rev-parse', `${request.capturedSha}^{tree}`]);
  const treeKey = `snapshot-tree:${treeSha.trim()}`;
  const key = {
    projectRelativePath: request.relativeProjectPath.split(path.sep).join('/') || '.',
    configOverrides: [
      ...request.configOverrides,
      { mutationScope: fieldOf(request.scope, 'paths'), labels: request.labels },
    ],
    headPolicy: request.headPolicy,
  };
  if (request.quick !== undefined) {
    const configOverrides = [...key.configOverrides, outsideTreeState(request)];
    return {
      cache: createFindingsCache({
        ...key,
        configOverrides,
        store,
        directory: undefined,
        mergeBaseSha: treeKey,
      }),
      onCached: (count) =>
        request.stderr.write(cachedLine({ label: 'head', count, directory: store.directory })),
    };
  }
  const resume = createResumeCache({
    cacheStore: store,
    kind: 'snapshot',
    treeKey,
    analyzers: request.analyzers,
    ...key,
  });
  if (resume === undefined) {
    return undefined;
  }
  return {
    cache: resume.cache,
    resumeDirectory: resume.directory,
    onCached: (count) =>
      request.stderr.write(resumedLine({ label: 'head', count, directory: resume.directory })),
  };
}

export function finishSnapshotResume(resume: unknown, toolErrors: readonly unknown[]): void {
  finishResume(isResume(resume) ? resume.resumeDirectory : undefined, toolErrors);
}

function isResume(value: unknown): value is SnapshotResume {
  return typeof fieldOf(value, 'onCached') === 'function' && fieldOf(value, 'cache') !== undefined;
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
    onCached: resume.onCached,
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
