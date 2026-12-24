import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, fieldsOf, listOf } from '../../../../../../shared/values/readers.mts';
import type { Finding } from '../../../static-checks/shared.mts';
import type { TestReport } from '../../../test-runners/typed/runner-types.mts';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import type { CoverageReport } from '../../typed/reporting.mts';
import { readProjectSource, withBranchSourceHashes } from '../source-hashes.mts';
import { sourceFilesCoverage } from './source-coverage.mts';
import { withoutUnreachableFallbacks } from './fallbacks/unreachable-fallbacks.mts';
import { findingPath, projectFile, toolErrorFinding } from '../test-report.mts';
import { normalizeCoverage } from '../tests.mts';

export const COVERAGE_REPORT_PATH = 'reports/quality/coverage/coverage-final.json';

function isCoverageReport(value: unknown): value is CoverageReport {
  return typeof value === 'object' && value !== null;
}

type ReadCoverage = { readonly report: CoverageReport } | { readonly unreadable: Finding };

function readCoverageReport(options: QualityAreaOptions): ReadCoverage {
  const text = readFileSync(path.join(options.projectRoot, COVERAGE_REPORT_PATH), 'utf8');
  let report: unknown;
  try {
    report = JSON.parse(text);
  } catch {
    return {
      unreadable: toolErrorFinding(options, {
        rule: 'tool-error',
        path: COVERAGE_REPORT_PATH,
        anchor: undefined,
        message:
          'The coverage report is not valid JSON. Check the coverage provider and regenerate the report.',
      }),
    };
  }
  if (!isCoverageReport(report)) {
    throw new TypeError('The coverage report is not an object');
  }
  return { report };
}

function negativeCountProblem(
  options: QualityAreaOptions,
  report: CoverageReport,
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

export function coverageReportProblem(options: QualityAreaOptions): Finding | undefined {
  const read = readCoverageReport(options);
  return 'unreadable' in read ? read.unreadable : negativeCountProblem(options, read.report);
}

function reachableCoverage(report: CoverageReport, projectRoot: string): CoverageReport {
  return Object.fromEntries(
    Object.entries(report).map(([file, coverage]) => [
      file,
      withoutUnreachableFallbacks(coverage, readProjectSource(projectRoot, file), file),
    ]),
  );
}

export function readCoverageFindings(
  options: QualityAreaOptions,
  testReport: TestReport,
): Finding[] {
  const read = readCoverageReport(options);
  if ('unreadable' in read) {
    return [read.unreadable];
  }
  const problem = negativeCountProblem(options, read.report);
  if (problem !== undefined) {
    return [problem];
  }
  return normalizeCoverage(
    withBranchSourceHashes(
      reachableCoverage(sourceFilesCoverage(read.report, options.projectRoot), options.projectRoot),
      options.projectRoot,
    ),
    options.analyzerName,
    { projectRoot: options.projectRoot, testCount: testReport.numTotalTests },
  );
}
