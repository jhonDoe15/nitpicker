import type { ReportEntry } from '../../../../shared/values/findings.mts';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import { analyzerNameOf } from '../../../../shared/values/analyzers.mts';

export type SplitReport = {
  readonly own: unknown;
  readonly carried: ReadonlyMap<string, unknown>;
};

export type CarryPlan = {
  readonly scheduled: readonly unknown[];
  readonly carriedBy: ReadonlyMap<unknown, readonly unknown[]>;
};

export type CarriedOutcome = {
  readonly reports: Map<string, unknown>;
  readonly timings: Map<string, number | undefined>;
  readonly toolErrors: ReportEntry[];
  readonly skipped: Map<string, unknown>;
};

function carries(analyzer: unknown): boolean {
  return fieldOf(analyzer, 'carries') === true;
}

function toolOf(finding: unknown): unknown {
  return fieldOf(finding, 'tool');
}

export function splitByTool(report: unknown, names: readonly string[]): SplitReport {
  const findings = listOf(fieldOf(report, 'findings'));
  return {
    own: {
      ...fieldsOf(report),
      findings: findings.filter((finding) => !names.includes(textOf(toolOf(finding)))),
    },
    carried: new Map(
      names.map((name) => [
        name,
        { findings: findings.filter((finding) => toolOf(finding) === name) },
      ]),
    ),
  };
}

function carrierOf(analyzer: unknown, carriers: ReadonlyMap<string, unknown>): unknown {
  const carrier = fieldOf(analyzer, 'carriedBy');
  return typeof carrier === 'string' ? carriers.get(carrier) : undefined;
}

type ProjectTest = (projectRoot: string) => boolean;

function isProjectTest(value: unknown): value is ProjectTest {
  return typeof value === 'function';
}

function isCarriedIn(analyzer: unknown, projectRoot: string): boolean {
  const carriedIn = fieldOf(analyzer, 'carriedIn');
  return !isProjectTest(carriedIn) || carriedIn(projectRoot);
}

/** Decides which analyzers run inside another one's task, for the project the run looks at. */
export function planCarried(analyzers: readonly unknown[], projectRoot: string): CarryPlan {
  const carriers = new Map(
    analyzers.filter(carries).map((analyzer) => [analyzerNameOf(analyzer), analyzer] as const),
  );
  const carried = new Set(
    analyzers.filter(
      (analyzer) =>
        carrierOf(analyzer, carriers) !== undefined && isCarriedIn(analyzer, projectRoot),
    ),
  );
  return {
    scheduled: analyzers.filter((analyzer) => !carried.has(analyzer)),
    carriedBy: Map.groupBy(carried, (analyzer) => carrierOf(analyzer, carriers)),
  };
}

export function carriedNames(plan: CarryPlan, analyzer: unknown): string[] {
  return (plan.carriedBy.get(analyzer) ?? []).map(analyzerNameOf);
}

function carrierFailure(
  outcome: CarriedOutcome,
  carrier: string,
  name: string,
): ReportEntry | undefined {
  const failure = outcome.toolErrors.find(({ tool }) => tool === carrier);
  return failure === undefined
    ? undefined
    : {
        ...failure,
        tool: name,
        message: `${carrier} runs the ${name} rules, and it failed: ${textOf(failure.message)}`,
      };
}

function recordSplit(
  outcome: CarriedOutcome,
  { carrier, names, report }: { carrier: string; names: readonly string[]; report: unknown },
): void {
  const failed = new Set(outcome.toolErrors.map(({ tool }) => tool));
  const split = splitByTool(report, names);
  outcome.reports.set(carrier, split.own);
  for (const name of names.filter((carriedName) => !failed.has(carriedName))) {
    outcome.reports.set(name, split.carried.get(name));
    outcome.timings.set(name, 0);
  }
}

function recordMissing(outcome: CarriedOutcome, carrier: string, names: readonly string[]): void {
  const failed = new Set(outcome.toolErrors.map(({ tool }) => tool));
  for (const name of names) {
    const failure = failed.has(name) ? undefined : carrierFailure(outcome, carrier, name);
    if (failure !== undefined) {
      outcome.toolErrors.push(failure);
    }
    if (outcome.skipped.has(carrier)) {
      outcome.skipped.set(name, outcome.skipped.get(carrier));
    }
  }
}

function recordCarried(
  outcome: CarriedOutcome,
  carrier: unknown,
  carried: readonly unknown[],
): void {
  const carrierName = analyzerNameOf(carrier);
  const names = carried.map(analyzerNameOf);
  const report = outcome.reports.get(carrierName);
  if (report === undefined) {
    recordMissing(outcome, carrierName, names);
    return;
  }
  recordSplit(outcome, { carrier: carrierName, names, report });
}

export function withCarriedOutcomes<O extends CarriedOutcome>(outcome: O, plan: CarryPlan): O {
  for (const [carrier, carried] of plan.carriedBy) {
    recordCarried(outcome, carrier, carried);
  }
  return outcome;
}
