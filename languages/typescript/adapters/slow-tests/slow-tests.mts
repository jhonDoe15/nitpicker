import path from 'node:path';
import { readOptional } from '../../../../shared/filesystem.mts';
import { RULE_IDS } from '../../../../shared/policy.mts';
import type { TestRunTime, TestTimeLimits } from './slow-test-rules.mts';
import type { Layout } from '../typed/head-policy.mts';
import { exceptionMatcher } from '../../../../shared/rules/exceptions.mts';
import {
  slowestRuns,
  slowTestBudget,
  slowTestFindings,
  slowTestLimits,
} from '../../../../shared/rules/slow-tests/slow-test-finding.mts';
import { readHeadPolicy, readLayout } from '../../preset/head-policy.mts';
import type { Finding } from '../static-checks/shared.mts';
import type { TestOptions, TestReport } from '../test-runners/typed/runner-types.mts';
import { type TestCall, testCallsOf } from './test-calls.mts';
import { isIntegrationTest } from './integration-tests.mts';
import { passedRuns, runKey } from './report-runs.mts';
import { retimeWithoutCoverage } from './rerun-timings.mts';

type SlowTestSettings = {
  readonly options: TestOptions;
  readonly limits: TestTimeLimits;
  readonly exceptions: readonly unknown[];
  readonly layout: Layout;
};

type Retime = (
  options: TestOptions,
  suspects: readonly TestRunTime[],
) => Promise<ReadonlyMap<string, number>>;

const SLOW_TEST_TOOL = 'test-runtime';

function matchedCalls(file: string, text: string, name: string): TestCall[] {
  const matched = testCallsOf(file, text).filter((call) => call.matcher.test(name));
  const named = matched.filter((call) => !call.dynamic);
  return named.length > 0 ? named : matched;
}

function callKey({ key, text }: TestCall): string {
  return JSON.stringify([key, text]);
}

function isEdited({
  run,
  head,
  base,
}: {
  readonly run: TestRunTime;
  readonly head: string;
  readonly base: string | undefined;
}): boolean {
  if (base === undefined) {
    return true;
  }
  const matched = matchedCalls(run.file, head, run.name);
  if (matched.every((call) => call.fileLevel)) {
    return head !== base;
  }
  const baseCalls = new Set(testCallsOf(run.file, base).map(callKey));
  return matched.some((call) => !baseCalls.has(callKey(call)));
}

function slowRuns(
  report: Pick<TestReport, 'testResults'>,
  { options, limits, exceptions, layout }: SlowTestSettings,
): TestRunTime[] {
  const budget = slowTestBudget(limits);
  const floor = Math.min(budget.unitTestSeconds, budget.integrationTestSeconds);
  const isExcepted = exceptionMatcher(exceptions);
  return slowestRuns(
    passedRuns(report, options.projectRoot).filter(
      (run) =>
        run.seconds > floor &&
        !layout.isExcluded(run.file) &&
        !isExcepted(RULE_IDS.slowTest, run.file),
    ),
    runKey,
  );
}

function isCounted(run: TestRunTime, options: TestOptions): boolean {
  if (options.baselineRoot === undefined) {
    return true;
  }
  const head = readOptional(options.projectRoot, run.file) ?? '';
  return isEdited({ run, head, base: readOptional(options.baselineRoot, run.file) });
}

function findingsFor(run: TestRunTime, { options, limits, layout }: SlowTestSettings): Finding[] {
  const head = readOptional(options.projectRoot, run.file) ?? '';
  const matched = matchedCalls(run.file, head, run.name);
  return slowTestFindings({
    tool: SLOW_TEST_TOOL,
    language: 'typescript',
    integration: isIntegrationTest(run.file, layout),
    limits,
    test: {
      path: run.file,
      name: `${path.posix.basename(run.file)} ${run.name}`,
      identity: `test:${run.name}`,
      seconds: run.seconds,
      ...(matched.length === 1 && matched[0] !== undefined ? { line: matched[0].line } : {}),
    },
  });
}

export async function readSlowTestFindings(
  options: TestOptions,
  report: Pick<TestReport, 'testResults'>,
  retime: Retime = retimeWithoutCoverage,
): Promise<Finding[]> {
  if (options.snapshot === 'base') {
    return [];
  }
  const { thresholds, exceptions } = readHeadPolicy();
  const settings = {
    options,
    limits: slowTestLimits(thresholds),
    exceptions,
    layout: readLayout(),
  };
  const suspects = slowRuns(report, settings).filter((run) => isCounted(run, options));
  if (suspects.length === 0) {
    return [];
  }
  const timings = await retime(options, suspects);
  return suspects.flatMap((run) =>
    findingsFor({ ...run, seconds: timings.get(runKey(run)) ?? run.seconds }, settings),
  );
}
