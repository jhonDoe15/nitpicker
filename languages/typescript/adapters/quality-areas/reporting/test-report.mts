import {
  TESTS_FAILED_RULE,
  TESTS_NOT_RUN_RULE,
} from '../../../../../shared/rules/finding-parts.mts';
import { troubleshootingError, withTroubleshooting } from '../../lint-engine/typed/tools.mts';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import type { Finding, NodeToolResult } from '../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';
import type {
  AssertionResult,
  TestFileResult,
  TestReport,
} from '../../test-runners/typed/runner-types.mts';
import {
  type CoverageReport,
  type Failure,
  type FailureContext,
  type ProcessOutput,
  type ProjectTestRun,
  type ToolErrorDetails,
  testsFailAnchor,
  testsFailHeadline,
  testsFailOnBase,
} from '../typed/reporting.mts';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../../shared/values/readers.mts';

export const COVERAGE_REPORT_PATH = 'reports/quality/coverage/coverage-final.json';

export const TEST_CONSOLE_REPORT_PATH = 'reports/quality/test-console/report.json';

import { sourceFilesCoverage } from './source-files/source-coverage.mts';
import { normalizeCoverage } from './tests.mts';

import { withBranchSourceHashes } from './source-hashes.mts';

import {
  type ReportedAssertion,
  firstLine,
  missingEnvironmentHints,
  missingSetupHints,
  timeoutText,
  unhandledErrors,
  unhandledErrorText,
  withSnapshotAdvice,
  assertionDetails,
} from './failure-lines.mts';
import { RUNNER_NAMES } from '../../../preset/test-runner/runners.mts';
import { failureGroupLines } from './reruns/rerun-groups.mts';
import { NO_RERUN_VERDICT, type RerunVerdict } from '../../test-runners/reruns/rerun-verdict.mts';

const COULD_NOT_RUN = 'could not run';

function notLoaded(failures: readonly Failure[]): Failure[] {
  return failures.filter(({ name }) => name === COULD_NOT_RUN);
}

function hasEntries<T>(list: readonly T[]): list is readonly [T, ...T[]] {
  return list.length > 0;
}

function isCoverageReport(value: unknown): value is CoverageReport {
  return typeof value === 'object' && value !== null;
}

type MockPin = { readonly mockPin?: RerunVerdict };

export function coverageFailureFindings(
  options: QualityAreaOptions,
  { report, result, runnerName, precedingCommands }: ProjectTestRun,
  { mockPin = NO_RERUN_VERDICT }: MockPin = {},
): Finding[] {
  const failures = testFailures(report, options.projectRoot);
  const [firstFailure] = failures;
  const unhandled = unhandledErrors(result.stderr);
  if (firstFailure === undefined && hasEntries(unhandled)) {
    return [
      toolErrorFinding(options, {
        rule: TESTS_NOT_RUN_RULE,
        path: unhandled[0].file === undefined ? '.' : findingPath(unhandled[0].file),
        message: unhandledErrorText(unhandled),
        anchor: testsFailAnchor(options.snapshot),
      }),
    ];
  }
  if (firstFailure === undefined) {
    throw troubleshootingError(
      `${runnerName} exited ${String(result.status)} without naming a failing test${formatProcessOutput(result)}`,
      testsFailAnchor(options.snapshot),
    );
  }
  const ran = failures.some(({ name }) => name !== COULD_NOT_RUN);
  return [
    toolErrorFinding(options, {
      rule: ran ? TESTS_FAILED_RULE : TESTS_NOT_RUN_RULE,
      path: findingPath(firstFailure.file),
      message: formatTestFailures(report, options.projectRoot, {
        runnerName,
        precedingCommands,
        snapshot: ran ? options.snapshot : undefined,
        mockPin: ran ? mockPin : NO_RERUN_VERDICT,
      }),
      anchor: testsFailAnchor(options.snapshot),
    }),
  ];
}

function readCoverageReport(options: QualityAreaOptions): CoverageReport {
  const report: unknown = JSON.parse(
    readFileSync(path.join(options.projectRoot, COVERAGE_REPORT_PATH), 'utf8'),
  );
  if (!isCoverageReport(report)) {
    throw new TypeError('The coverage report is not an object');
  }
  return report;
}

export function coverageReportProblem(
  options: QualityAreaOptions,
  report = readCoverageReport(options),
): Finding | undefined {
  const broken = Object.entries(report).find(([, fileCoverage]) =>
    Object.values(fieldsOf(fieldOf(fileCoverage, 'b'))).some((counts) =>
      listOf(counts).some((count) => typeof count === 'number' && count < 0),
    ),
  );
  if (broken === undefined) {
    return undefined;
  }
  return toolErrorFinding(options, {
    rule: 'tool-error',
    path: findingPath(projectFile(options.projectRoot, broken[0])),
    anchor: undefined,
    message:
      'The coverage report contains a negative branch count. Check the coverage provider and regenerate the report.',
  });
}

export function readCoverageFindings(
  options: QualityAreaOptions,
  testReport: TestReport,
): Finding[] {
  const report = readCoverageReport(options);
  const problem = coverageReportProblem(options, report);
  if (problem !== undefined) {
    return [problem];
  }
  return normalizeCoverage(
    withBranchSourceHashes(sourceFilesCoverage(report, options.projectRoot), options.projectRoot),
    options.analyzerName,
    { projectRoot: options.projectRoot, testCount: testReport.numTotalTests },
  );
}

export function readTestReport(
  reportPath: string,
  result: NodeToolResult,
  { runnerName, snapshot }: { readonly runnerName: string; readonly snapshot: string | undefined },
): unknown {
  try {
    const report: unknown = JSON.parse(readFileSync(reportPath, 'utf8'));
    return report;
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    throw troubleshootingError(
      `${runnerName} exited ${String(result.status)} without a readable test report: ${reason}${formatProcessOutput(result)}`,
      testsFailAnchor(snapshot),
      { cause: error },
    );
  }
}

export function toolErrorFinding(
  options: Pick<QualityAreaOptions, 'analyzerName'>,
  { rule, path: findingPath = '.', message, anchor }: ToolErrorDetails,
): Finding {
  return {
    tool: options.analyzerName,
    rule,
    path: findingPath,
    identity: rule,
    message: anchor === undefined ? message : withTroubleshooting(message, anchor),
    classification: 'tool-error',
  };
}

function isFailedAssertion(assertion: AssertionResult | undefined): assertion is AssertionResult {
  return assertion?.status === 'failed';
}

function testFailures(report: TestReport | undefined, projectRoot: string): Failure[] {
  const failures: Failure[] = [];
  const testResults: readonly (TestFileResult | undefined)[] = Array.isArray(report?.testResults)
    ? report.testResults
    : [];
  for (const testResult of testResults) {
    const file = projectFile(projectRoot, testResult?.name);
    const assertions: readonly (AssertionResult | undefined)[] = Array.isArray(
      testResult?.assertionResults,
    )
      ? testResult.assertionResults
      : [];
    const failedAssertions = assertions.filter(isFailedAssertion);
    for (const assertion of failedAssertions) {
      failures.push({
        file,
        ...assertionDetails(reportedAssertion(assertion), {
          testFile: absoluteFile(projectRoot, testResult?.name),
          projectRoot,
        }),
        name: assertionName(assertion),
        assertion:
          timeoutText(reportedAssertion(assertion)) ??
          withSnapshotAdvice(
            firstLine(assertion.failureMessages?.find((message) => typeof message === 'string')),
          ),
      });
    }
    if (failedAssertions.length === 0 && testResult?.status === 'failed') {
      failures.push({ file, name: COULD_NOT_RUN, assertion: firstLine(testResult.message) });
    }
  }
  return failures;
}

function reportedAssertion(assertion: AssertionResult): ReportedAssertion {
  return assertion;
}

function absoluteFile(projectRoot: string, name: unknown): string | undefined {
  return typeof name === 'string' ? path.resolve(projectRoot, name) : undefined;
}

function projectFile(projectRoot: string, name: unknown): string {
  if (typeof name !== 'string') {
    return '<unknown test file>';
  }
  const relativePath = path.relative(projectRoot, name).replaceAll('\\', '/');
  return relativePath.startsWith('..') || path.isAbsolute(relativePath) ? name : relativePath;
}

function findingPath(file: string): string {
  return file.startsWith('<') || file.startsWith('..') || path.isAbsolute(file) ? '.' : file;
}

function precedingNote(precedingCommands: unknown): string[] {
  const commands = listOf(precedingCommands);
  if (commands.length === 0) {
    return [];
  }
  const steps = commands.map((command) => `"${textOf(command)}"`).join(', ');
  const which = commands.length === 1 ? 'that step' : 'those steps';
  return [
    `The test script runs ${steps} before the tests; nitpicker runs only the test command, ` +
      `so run ${which} first if the tests need it.`,
  ];
}

function failureEntry({ file, name, assertion }: Failure): string {
  return `${file} > ${name}${assertion === '' ? '' : `: ${assertion}`}`;
}

export function formatTestFailures(
  report: TestReport | undefined,
  projectRoot: string,
  {
    runnerName,
    precedingCommands,
    snapshot,
    mockPin = NO_RERUN_VERDICT,
  }: FailureContext & MockPin = {},
): string {
  if (snapshot === 'base') {
    const failures = testFailures(report, projectRoot);
    return [
      testsFailOnBase(failures.map(failureEntry)),
      ...missingEnvironmentHints(notLoaded(failures)),
    ].join('\n');
  }
  return [
    failureText(report, projectRoot, { runnerName, mockPin }),
    ...precedingNote(precedingCommands),
  ].join('\n');
}

function failureText(
  report: TestReport | undefined,
  projectRoot: string,
  { runnerName, mockPin = NO_RERUN_VERDICT }: FailureContext & MockPin,
): string {
  const failures = testFailures(report, projectRoot);
  const failedCount =
    typeof report?.numFailedTests === 'number' && Number.isInteger(report.numFailedTests)
      ? Math.max(report.numFailedTests, failures.length)
      : failures.length;
  if (failures.length === 0) {
    const headline = testsFailHeadline(failedCount, 'coverage, CRAP and mutation were skipped');
    return `${headline.slice(0, -1)}; the report named no test.`;
  }
  return [
    ...failureGroupLines(failures, { verdict: mockPin, failedCount, runnerName }),
    ...(runnerName === RUNNER_NAMES.vitest ? missingSetupHints(failures) : []),
    ...missingEnvironmentHints(notLoaded(failures)),
  ].join('\n');
}

function assertionName(assertion: AssertionResult): string {
  if (typeof assertion.fullName === 'string') {
    return assertion.fullName;
  }
  if (typeof assertion.title === 'string') {
    return assertion.title;
  }
  return '<unknown test>';
}

function hasText(value: unknown): value is string {
  return typeof value === 'string' && value.trim().length > 0;
}

export function formatProcessOutput(result: ProcessOutput): string {
  const output = [result.stderr, result.stdout]
    .filter(hasText)
    .map((value) => value.trim())
    .join('\n');
  return output.length > 0 ? `\nProcess output:\n${output}` : '';
}
