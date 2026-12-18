import { planSnapshotSkips, type PlannedAnalyzer } from './plan.mts';
import { layoutRoots } from './layout-roots.mts';
import { fieldOf, listOf } from '../../../shared/values/readers.mts';
import type { AnalyzerRun } from '../execution/run-analyzers.mts';

type SkipPlan = {
  readonly skipped: readonly string[];
  readonly affected: readonly unknown[];
};

type SkipSettings = {
  readonly analyzers: readonly unknown[];
  readonly sharded?: unknown;
  readonly configOverrides?: unknown;
  readonly repositoryRoot: string;
  readonly headPolicy: unknown;
  readonly headProjectRoot: string;
};

type RunReports = { readonly reports: ReadonlyMap<string, unknown> };

type Snapshots = { readonly mergeBaseSha: string; readonly headSha: string };

function nameOf(analyzer: unknown): unknown {
  return fieldOf(analyzer, 'name');
}

function isPlanned(analyzer: unknown): analyzer is PlannedAnalyzer {
  return typeof nameOf(analyzer) === 'string';
}

export function skipPlanOf(settings: SkipSettings, comparison: Snapshots): SkipPlan {
  const everything = settings.analyzers.map(nameOf);
  const unplanned = { skipped: [], affected: everything };
  const planned = settings.analyzers.filter(isPlanned);
  const wellFormed = planned.length === settings.analyzers.length;
  if (!wellFormed || settings.sharded === true || listOf(settings.configOverrides).length > 0) {
    return unplanned;
  }
  return planSnapshotSkips({
    analyzers: planned,
    roots: layoutRoots(settings),
    repositoryRoot: settings.repositoryRoot,
    mergeBaseSha: comparison.mergeBaseSha,
    headSha: comparison.headSha,
  });
}

export function endsEarly(skipPlan: SkipPlan): boolean {
  return skipPlan.affected.length === 0 && skipPlan.skipped.length > 0;
}

export function withoutSkipped(
  analyzers: readonly unknown[],
  skipPlan: SkipPlan,
): readonly unknown[] {
  const skipped = new Set<unknown>(skipPlan.skipped);
  return skipped.size === 0
    ? analyzers
    : analyzers.filter((analyzer) => !skipped.has(nameOf(analyzer)));
}

function emptyRun(): AnalyzerRun {
  return {
    reports: new Map(),
    timings: new Map(),
    toolErrors: [],
    skipped: new Map(),
    metadata: new Map(),
  };
}

function reportsOf({ reports }: RunReports): ReadonlyMap<string, unknown> {
  return reports instanceof Map ? reports : new Map();
}

export function carryBaseReports<Run extends RunReports>({
  baseRun,
  headRun,
  skipPlan,
  analyzers,
}: {
  readonly baseRun: RunReports;
  readonly headRun: Run;
  readonly skipPlan: SkipPlan;
  readonly analyzers: readonly unknown[];
}): { readonly analyzers: readonly unknown[]; readonly headRun: Run } {
  if (skipPlan.skipped.length === 0) {
    return { analyzers, headRun };
  }
  const skipped = new Set<unknown>(skipPlan.skipped);
  const carried = new Map([...reportsOf(baseRun)].filter(([name]) => skipped.has(name)));
  const carriedNames = new Set<unknown>(carried.keys());
  const compared = analyzers.filter(
    (analyzer) => !skipped.has(nameOf(analyzer)) || carriedNames.has(nameOf(analyzer)),
  );
  return {
    analyzers: compared,
    headRun: { ...headRun, reports: new Map([...reportsOf(headRun), ...carried]) },
  };
}

export async function runUnlessSkipped(
  analyzers: readonly unknown[],
  skipPlan: SkipPlan,
  run: (runnable: readonly unknown[]) => Promise<AnalyzerRun>,
): Promise<AnalyzerRun> {
  const runnable = withoutSkipped(analyzers, skipPlan);
  return runnable.length === 0 ? emptyRun() : await run(runnable);
}
