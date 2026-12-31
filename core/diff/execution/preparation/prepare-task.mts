import path from 'node:path';
import { PACKAGE_ROOT } from '../../../tooling/tool-resolution.mts';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { present } from '../../../../shared/near-duplicates/tree/nodes.mts';
import {
  type Invocation,
  type ValidAnalyzer,
  validateAnalyzer,
  validateInvocation,
} from '../validation/analyzers.mts';
import type { CarriedTask, TaskCheckpoint } from '../tasks.mts';
import {
  type AnalyzerMetadata,
  recoverAnalyzerVersion,
  resolveAnalyzerMetadata,
  withResolvedMetadata,
} from '../report/analyzer-metadata.mts';
import {
  type FileCounter,
  deadlineScaleOf,
  memoryEstimate,
  moduleAllowanceMs,
  projectFileCount,
  scaledDeadlineMs,
  scaledFileCount,
} from './project-size.mts';

export type TaskContext = {
  readonly projectRoot: string;
  readonly policyRoot: string;
  readonly toolRoot: unknown;
  readonly snapshot: string;
  readonly baselineRoot: unknown;
  readonly baselineMovesFile: unknown;
  readonly liveProjectRoot: string;
  readonly mutationScope: unknown;
  readonly logRoot: unknown;
  readonly countFiles?: FileCounter;
  readonly carried?: readonly CarriedTask[];
  readonly carriedAnalyzers?: readonly unknown[];
};

export type PreparedTask = {
  readonly name: string;
  readonly dependencies: readonly string[];
  readonly toleratedDependencyErrors: readonly string[];
  readonly concurrencyWeight: number;
  readonly concurrencyGroup: string | undefined;
  readonly executionPriority: number;
  readonly timeoutMs: number;
  readonly sizeAllowanceMs: number;
  readonly memoryMegabytes: number;
  readonly ownProcessMegabytes: number;
  readonly configuredTimeout: boolean;
  readonly reportedTools: readonly string[];
  readonly projectRoot: string;
  readonly acceptedExitCodes: readonly number[];
  readonly invocation: Invocation;
  readonly checkpoint?: TaskCheckpoint | undefined;
  readonly carried?: readonly CarriedTask[] | undefined;
};

const DEFAULT_ANALYZER_TIMEOUT_MS = 5 * 60 * 1000;
const DEFAULT_PER_THOUSAND_FILES_MS = 60 * 1000;

function deadlineScale(analyzer: Record<string, unknown>): ReturnType<typeof deadlineScaleOf> {
  const own = deadlineScaleOf(analyzer);
  if (own !== undefined || typeof analyzer['timeoutMs'] === 'number') {
    return own;
  }
  return {
    perThousandFiles: DEFAULT_PER_THOUSAND_FILES_MS,
    extensions: textsOf(fieldOf(analyzer['memoryScale'], 'extensions')),
  };
}

function sizeAllowanceMs(
  analyzer: Record<string, unknown>,
  liveProjectRoot: string,
  countFiles: FileCounter,
): number {
  const scale = deadlineScale(analyzer);
  if (analyzer['configuredTimeout'] === true || scale === undefined) {
    return 0;
  }
  const modulesMs = moduleAllowanceMs(analyzer, liveProjectRoot);
  return scaledDeadlineMs(modulesMs, scale, scaledFileCount(scale, liveProjectRoot, countFiles));
}

function baseTimeoutMs(analyzer: Record<string, unknown>): number {
  return typeof analyzer['timeoutMs'] === 'number'
    ? analyzer['timeoutMs']
    : DEFAULT_ANALYZER_TIMEOUT_MS;
}

function logLocation(
  logRoot: unknown,
  liveProjectRoot: string,
): { readonly logRoot?: string; readonly logLabel?: string } {
  if (typeof logRoot !== 'string') {
    return {};
  }
  const relative = path.relative(liveProjectRoot, logRoot);
  const inside = relative !== '' && !relative.startsWith('..') && !path.isAbsolute(relative);
  return { logRoot, logLabel: inside ? relative.split(path.sep).join('/') : logRoot };
}

export type Preparation =
  | { readonly kind: 'ready'; readonly task: PreparedTask; readonly metadata: AnalyzerMetadata }
  | { readonly kind: 'failed'; readonly error: unknown; readonly metadata: AnalyzerMetadata };

function failedPreparation(
  analyzer: unknown,
  error: unknown,
  metadata: AnalyzerMetadata,
): Preparation {
  return {
    kind: 'failed',
    error,
    metadata: present(recoverAnalyzerVersion(analyzer, metadata)),
  };
}

export function prepareTask(
  analyzer: unknown,
  context: TaskContext,
  previous: AnalyzerMetadata | undefined,
): Preparation {
  const { policyRoot, liveProjectRoot } = context;
  const resolution = resolveAnalyzerMetadata(analyzer, { liveProjectRoot, policyRoot }, previous);
  if (resolution.kind === 'failed') {
    return failedPreparation(analyzer, resolution.error, resolution.metadata);
  }
  try {
    return {
      kind: 'ready',
      task: createTask(analyzer, resolution.metadata, context),
      metadata: resolution.metadata,
    };
  } catch (error) {
    return failedPreparation(analyzer, error, resolution.metadata);
  }
}

function createTask(
  source: unknown,
  metadata: AnalyzerMetadata,
  context: TaskContext,
): PreparedTask {
  const { liveProjectRoot } = context;
  const countFiles = context.countFiles ?? projectFileCount;
  const carried = context.carried ?? [];
  const analyzer = withResolvedMetadata(source, metadata);
  validateAnalyzer(analyzer);
  const invocation = analyzer.createInvocation.call(
    source,
    invocationContext(analyzer, context, carried),
  );
  validateInvocation(analyzer.name, invocation);
  const allowanceMs = sizeAllowanceMs(analyzer, liveProjectRoot, countFiles);
  const memory = memoryEstimate(analyzer, liveProjectRoot, countFiles);
  return {
    ...declaredTaskFields(analyzer),
    timeoutMs: baseTimeoutMs(analyzer) + allowanceMs,
    sizeAllowanceMs: allowanceMs,
    memoryMegabytes: memory.total,
    ownProcessMegabytes: memory.ownProcess,
    reportedTools: [...(analyzer.reportedTools ?? []), ...carried.map(({ name }) => name)],
    projectRoot: context.projectRoot,
    invocation,
    ...(carried.length === 0 ? {} : { carried }),
  };
}

type Invocable = Pick<ValidAnalyzer, 'name' | 'createInvocation'> &
  Readonly<Record<string, unknown>>;

function isInvocable(analyzer: unknown): analyzer is Invocable {
  return typeof fieldOf(analyzer, 'createInvocation') === 'function';
}

function carriedArguments(context: TaskContext): Readonly<Record<string, readonly string[]>> {
  return Object.fromEntries(
    (context.carriedAnalyzers ?? []).filter(isInvocable).map((carried) => {
      const invocation = carried.createInvocation(aloneContext(carried, context));
      validateInvocation(carried.name, invocation);
      return [carried.name, invocation.args.slice(1)];
    }),
  );
}

function aloneContext(analyzer: Readonly<Record<string, unknown>>, context: TaskContext): object {
  const { projectRoot, policyRoot, toolRoot, snapshot, liveProjectRoot } = context;
  return {
    projectRoot,
    policyRoot: analyzer['policyFromPackage'] === true ? PACKAGE_ROOT : policyRoot,
    projectPolicyRoot: policyRoot,
    toolRoot,
    snapshot,
    baselineRoot: context.baselineRoot,
    baselineMovesFile: context.baselineMovesFile,
    liveProjectRoot,
    ...(context.mutationScope === undefined ? {} : { mutationScope: context.mutationScope }),
    ...logLocation(context.logRoot, liveProjectRoot),
  };
}

function invocationContext(
  analyzer: ValidAnalyzer,
  context: TaskContext,
  carried: NonNullable<TaskContext['carried']>,
): object {
  return {
    ...aloneContext(analyzer, context),
    ...(carried.length === 0
      ? {}
      : {
          carried: carried.map(({ name }) => name),
          carriedArguments: carriedArguments(context),
        }),
  };
}

function declaredTaskFields(analyzer: ValidAnalyzer) {
  return {
    name: analyzer.name,
    dependencies: analyzer.dependencies ?? [],
    toleratedDependencyErrors: analyzer.toleratedDependencyErrors ?? [],
    concurrencyWeight: analyzer.concurrencyWeight ?? 1,
    concurrencyGroup: analyzer.concurrencyGroup,
    executionPriority: analyzer.executionPriority ?? 0,
    configuredTimeout: analyzer['configuredTimeout'] === true,
    acceptedExitCodes: [0, ...(analyzer.findingExitCodes ?? [])],
  };
}
