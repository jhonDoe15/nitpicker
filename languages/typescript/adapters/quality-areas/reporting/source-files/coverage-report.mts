import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, fieldsOf, listOf } from '../../../../../../shared/values/readers.mts';
import type { Finding } from '../../../static-checks/shared.mts';
import type { TestReport } from '../../../test-runners/typed/runner-types.mts';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import type { CoverageReport } from '../../typed/reporting.mts';
import { parseReportJson } from '../../runners/tooling.mts';
import { withBranchSourceHashes } from '../source-hashes.mts';
import { findingPath, projectFile, toolErrorFinding } from '../test-report.mts';
import { normalizeCoverage } from '../tests.mts';
import { sourceFilesCoverage } from './source-coverage.mts';

export const COVERAGE_REPORT_PATH = 'reports/quality/coverage/coverage-final.json';

function isCoverageReport(value: unknown): value is CoverageReport {
  return typeof value === 'object' && value !== null;
}

function readCoverageReport(options: QualityAreaOptions): CoverageReport {
  const report = parseReportJson(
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
