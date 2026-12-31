import type { ReportEntry } from '../../../../shared/values/findings.mts';
import { fieldOf, fieldsOf, listOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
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
  const { unanswered: _unanswered, ...fields } = fieldsOf(report);
  return {
    own: {
      ...fields,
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

/** A carried analyzer that runs on its own whenever its carrier does not answer it cleanly. */
function runsAlone(analyzer: unknown): boolean {
  return fieldOf(analyzer, 'runsAloneWhenUnanswered') === true;
}

export function unansweredBy(report: unknown): string[] {
  return textsOf(fieldOf(report, 'unanswered'));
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

type Limited = {
  readonly name: string;
  readonly timeoutMs: number;
  readonly memoryMegabytes?: number | undefined;
};

/** Gives a carrier the time and memory of the analyzers that would otherwise run on their own. */
export function withCarriedLimits<Task extends Limited>(
  tasks: readonly Task[],
  carriedTasks: readonly Task[],
  plan: CarryPlan,
): Task[] {
  const added = new Map(
    [...plan.carriedBy].map(([carrier, carried]) => {
      const names = new Set(carried.filter(runsAlone).map(analyzerNameOf));
      return [analyzerNameOf(carrier), carriedTasks.filter(({ name }) => names.has(name))] as const;
    }),
  );
  return tasks.map((task) =>
    (added.get(task.name) ?? []).reduce<Task>(
      (limited, extra) => ({
        ...limited,
        timeoutMs: limited.timeoutMs + extra.timeoutMs,
        memoryMegabytes: (limited.memoryMegabytes ?? 0) + (extra.memoryMegabytes ?? 0),
      }),
      task,
    ),
  );
}

export function carriedNames(plan: CarryPlan, analyzer: unknown): string[] {
  return (plan.carriedBy.get(analyzer) ?? []).map(analyzerNameOf);
}

function ownRunsOf(
  outcome: CarriedOutcome,
  carrier: string,
  carried: readonly unknown[],
): string[] {
  const report = outcome.reports.get(carrier);
  const names = carried.filter(runsAlone).map(analyzerNameOf);
  if (report !== undefined) {
    const unanswered = new Set(unansweredBy(report));
    return names.filter((name) => unanswered.has(name));
  }
  return outcome.skipped.has(carrier) ? [] : names;
}

/** The carried analyzers that have to run on their own after all. */
export function needingOwnRun(outcome: CarriedOutcome, plan: CarryPlan): ReadonlySet<string> {
  return new Set(
    [...plan.carriedBy].flatMap(([carrier, carried]) =>
      ownRunsOf(outcome, analyzerNameOf(carrier), carried),
    ),
  );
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
  apart: ReadonlySet<string>,
): void {
  const failed = new Set([...outcome.toolErrors.map(({ tool }) => tool), ...apart]);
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
  { carrier, carried }: { carrier: unknown; carried: readonly unknown[] },
  apart: ReadonlySet<string>,
): void {
  const carrierName = analyzerNameOf(carrier);
  const names = carried.map(analyzerNameOf);
  const report = outcome.reports.get(carrierName);
  if (report === undefined) {
    recordMissing(
      outcome,
      carrierName,
      names.filter((name) => !apart.has(name)),
    );
    return;
  }
  recordSplit(outcome, { carrier: carrierName, names, report }, apart);
}

export function withCarriedOutcomes<O extends CarriedOutcome>(
  outcome: O,
  plan: CarryPlan,
  apart: ReadonlySet<string> = new Set(),
): O {
  for (const [carrier, carried] of plan.carriedBy) {
    recordCarried(outcome, { carrier, carried }, apart);
  }
  return outcome;
}
