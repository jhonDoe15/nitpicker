import { writeDiffReports } from '../reporting/reporters.mts';
import { partialRunField as partialRunOf } from '../reporting/partial-run/partial-run.mts';
import { runStamp } from '../reporting/run-stamp/run-stamp.mts';
import path from 'node:path';
import { resolveComparison, captureWorkingTree, hasSameTree } from '../git/repository/git.mts';
import { withMovesFile } from '../git/patches/moves-file.mts';
import { withComparisonKeys } from '../cache/keys/comparison-keys.mts';
import { finishResume, resumeDirectory } from '../cache/resume/resume-cache.mts';
import {
  type DiffReport,
  allSkippedReport,
  combineAnalyzerReports,
  noChangesReport,
} from './results.mts';
import {
  headResumePlace,
  quickScoped,
  runCached,
  runHeadAnalyzers,
  toolRoot,
} from './quick/head-run.mts';
import { type Comparison, readSnapshotLayout, withSnapshotRoots } from './snapshots/layout.mts';
import { withPreparedDependencies } from './snapshots/dependencies.mts';
import { type AnalyzerRun, analyzerRunOptions, runAnalyzers } from '../execution/run-analyzers.mts';
import type { ComparisonRun } from './base-red/compare-analyzers.mts';
import { carried, planOf, runnableOf, stopsEarly, unlessSkipped } from './snapshots/skips.mts';
import { baselineOf, runWithoutProject } from './snapshots/new-project/new-project.mts';
import type { CaptureHead } from './snapshots/run-types.mts';
import type { Checkpoints } from '../execution/tasks.mts';
import type {
  BaseSetup,
  DiffOptions,
  PolicyContext,
  RunContext,
  Settings,
  SnapshotContext,
} from './snapshots/diff-types.mts';
import { fieldsOf, listOf, textOf } from '../../../shared/values/readers.mts';
import { entriesOf } from '../../../shared/values/findings.mts';
import { typescriptRuntime } from '../../languages/typescript-runtime.mts';

export type { DiffOptions } from './snapshots/diff-types.mts';

const sameTree: (repositoryRoot: string, left: string, right: string) => boolean = hasSameTree;
const captureTree: CaptureHead = captureWorkingTree;
type ReportPlace = { readonly projectPath: string; readonly repositoryRoot: string };
const writeReports: (outputRoot: string, report: DiffReport, location: ReportPlace) => unknown =
  writeDiffReports;
const withPolicyFile: <T>(policy: unknown, operation: (file: unknown) => Promise<T>) => Promise<T> =
  typescriptRuntime.withHeadPolicyFileAsync;
const stampOf: (request: {
  readonly projectRoot: string;
  readonly outputRoot: string;
}) => Readonly<Record<string, unknown>> = runStamp;
export async function runQualityDiff(options: DiffOptions): Promise<DiffReport> {
  const settings = withDefaults(options);
  const startedAt = Date.now();
  const stamp = stampOf({ ...settings, projectRoot: settings.headProjectRoot });
  const comparison = resolveSnapshots(settings);
  const report = sameTree(settings.repositoryRoot, comparison.mergeBaseSha, comparison.headSha)
    ? noChangesReport({ ...settings, comparison, startedAt })
    : await compareChanges(settings, comparison, startedAt);
  report.summary.elapsedMs = Date.now() - startedAt;
  const projectPath = settings.projectRelativePath;
  Object.assign(report.summary, stamp, partialRunOf(settings.partialRun), {
    projectPath: projectPath.replaceAll(path.sep, '/'),
  });
  const location = { projectPath, repositoryRoot: settings.repositoryRoot };
  writeReports(settings.outputRoot, report, location);
  const resumed = headResumePlace(settings, comparison);
  finishResume(resumed === undefined ? undefined : resumeDirectory(resumed), report.toolErrors);
  return report;
}

function compareChanges(
  settings: Settings,
  comparison: Comparison,
  startedAt: number,
): Promise<DiffReport> {
  const layout = readSnapshotLayout(settings, comparison);
  return withSnapshotRoots({ settings, comparison, layout }, (roots) =>
    compareSnapshots({ settings, comparison, layout, roots, startedAt }),
  );
}

function isCapture(value: unknown): value is CaptureHead {
  return typeof value === 'function';
}

function given(value: unknown, fallback: unknown): unknown {
  return value === undefined ? fallback : value;
}

function withDefaults(options: DiffOptions): Settings {
  return {
    ...options,
    headProjectRoot:
      options.headProjectRoot ?? path.join(options.repositoryRoot, options.projectRelativePath),
    includeWorkingTree: options.includeWorkingTree === true,
    captureHead: isCapture(options.captureHead) ? options.captureHead : captureTree,
    additionalToolErrors: entriesOf(options.additionalToolErrors),
    configOverrides: listOf(options.configOverrides),
    headPolicy: given(options.headPolicy, {}),
  };
}

function resolveSnapshots({
  repositoryRoot,
  requestedBaseRef,
  includeWorkingTree,
  captureHead,
}: Settings): Comparison {
  const committed = resolveComparison(repositoryRoot, String(requestedBaseRef));
  return includeWorkingTree
    ? { ...committed, headSha: textOf(captureHead(repositoryRoot, committed.headSha)) }
    : committed;
}

function resolvedBaseSetup({ settings, layout, roots }: SnapshotContext): BaseSetup {
  return {
    analyzers: settings.analyzers,
    headPolicy: settings.headPolicy,
    configOverrides: settings.configOverrides,
    ...fieldsOf(
      settings.resolveBaseSetup?.({
        ...roots,
        liveProjectRoot: settings.headProjectRoot,
        moves: layout.moves,
        analyzers: settings.analyzers,
      }),
    ),
  };
}

async function compareSnapshots(context: SnapshotContext): Promise<DiffReport> {
  const { settings, roots, comparison, startedAt } = context;
  const skipPlan = planOf(settings, comparison);
  const baseSetup = resolvedBaseSetup(context);
  if (stopsEarly(skipPlan)) {
    return allSkippedReport({
      ...settings,
      comparison,
      startedAt,
      skippedAnalyzers: skipPlan.skipped,
    });
  }
  const setupContext = { ...context, baseSetup, skipPlan };
  return await withPreparedDependencies(
    runnableOf(settings.analyzers, skipPlan),
    { ...roots, liveProjectRoot: settings.headProjectRoot, toolRoot },
    () => runWithPolicyFiles(setupContext),
  );
}

function runWithPolicyFiles(context: PolicyContext): Promise<DiffReport> {
  const { settings, baseSetup } = context;
  return withPolicyFile(settings.headPolicy, (headPolicyFile) =>
    withBasePolicyFile(
      { basePolicy: baseSetup.headPolicy, headPolicy: settings.headPolicy, headPolicyFile },
      (basePolicyFile) => runAndCombine({ ...context, headPolicyFile, basePolicyFile }),
    ),
  );
}

function withBasePolicyFile<T>(
  {
    basePolicy,
    headPolicy,
    headPolicyFile,
  }: {
    readonly basePolicy: unknown;
    readonly headPolicy: unknown;
    readonly headPolicyFile: unknown;
  },
  operation: (file: unknown) => Promise<T>,
): Promise<T> {
  return JSON.stringify(basePolicy) === JSON.stringify(headPolicy)
    ? operation(headPolicyFile)
    : withPolicyFile(basePolicy, operation);
}

async function runAndCombine(context: RunContext): Promise<DiffReport> {
  const { settings, comparison, layout, startedAt, baseSetup } = context;
  const baseRun = await runBaseSide(context);
  const ranHead = await withMovesFile(layout.moves.files, (baselineMovesFile) =>
    runHeadAnalyzers(context, baselineMovesFile),
  );
  const { analyzers, headRun } = carried({
    analyzers: settings.analyzers,
    baseRun,
    headRun: ranHead,
    skipPlan: context.skipPlan,
  });
  return combineAnalyzerReports({
    headRoot: context.roots.headSnapshotRoot,
    fixRecipes: [...listOf(settings.fixRecipes)],
    analyzers,
    policyAnalyzers: settings.analyzers,
    skippedAnalyzers: context.skipPlan.skipped,
    baseRun,
    headRun,
    baseToHeadRenames: layout.moves.files,
    baseToHeadDirectories: layout.moves.directories,
    baseToHeadPackages: layout.moves.packages,
    baseToHeadDeclared: layout.moves.declared,
    touchedCode: layout.touchedCode,
    comparison,
    startedAt,
    additionalToolErrors: settings.additionalToolErrors,
    configOverrides: settings.configOverrides,
    policies: { base: baseSetup.headPolicy, head: settings.headPolicy },
    scope: settings.scope,
    labels: settings.labels,
    quick: settings.quick,
    staged: settings.staged,
    notices: listOf(
      settings.describeNotices?.([...layout.touchedCode.changedLines.keys()], {
        mergeBaseSha: comparison.mergeBaseSha,
        touchedPaths: [...layout.touchedPaths],
      }),
    ),
  });
}

function runBaseAnalyzers(
  context: RunContext,
  baseAnalyzers: readonly unknown[],
  checkpoints?: Checkpoints,
): Promise<AnalyzerRun> {
  const { settings, roots, basePolicyFile } = context;
  return unlessSkipped(baseAnalyzers, context.skipPlan, (analyzersToRun) =>
    runAnalyzers({
      analyzers: analyzersToRun,
      projectRoot: roots.baseProjectRoot,
      policyRoot: roots.headSnapshotRoot,
      toolRoot,
      liveProjectRoot: settings.headProjectRoot,
      headPolicyFile: basePolicyFile,
      snapshot: 'base',
      baselineRoot: undefined,
      baselineMovesFile: undefined,
      mutationScope: undefined,
      checkpoints,
      ...analyzerRunOptions({ outputRoot: settings.outputRoot, runTasks: settings.runTasks }),
    }),
  );
}

function runBaseSide(context: RunContext): Promise<ComparisonRun> {
  const { settings, comparison, layout, roots, baseSetup } = context;
  const analyzers = quickScoped(settings, layout, listOf(baseSetup.analyzers));
  if (baselineOf(roots.baseProjectRoot) === undefined) {
    return unlessSkipped(analyzers, context.skipPlan, (runnable) =>
      Promise.resolve(runWithoutProject(runnable)),
    );
  }
  if (settings.cacheStore === undefined) {
    return runBaseAnalyzers(context, analyzers);
  }
  return runCached({
    settings,
    mergeBaseSha: comparison.mergeBaseSha,
    projectRelativePath: layout.baseProjectRelativePath,
    configOverrides: baseSetup.configOverrides,
    headPolicy: baseSetup.headPolicy,
    label: 'base',
    analyzers: withComparisonKeys(analyzers, {
      touchedPaths: [...layout.touchedPaths],
      headRoot: roots.headSnapshotRoot,
      mergeBaseSha: comparison.mergeBaseSha,
      quick: settings.quick !== undefined,
    }),
    policyRoot: roots.headSnapshotRoot,
    run: (baseAnalyzers, checkpoints) => runBaseAnalyzers(context, baseAnalyzers, checkpoints),
  });
}
