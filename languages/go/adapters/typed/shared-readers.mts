import { structureFindings as untypedStructureFindings } from '../../../../shared/function-reports/structure-report.mts';
import { testRuntimeReport as untypedTestRuntimeReport } from '../../../../shared/rules/test-runtime/classify.mts';
import { slowTestFindings as untypedSlowTestFindings } from '../../../../shared/rules/slow-tests/slow-test-finding.mts';
import { fieldOf, listOf } from '../../../../shared/values/readers.mts';
import type { FindingRow } from '../go-types.mts';

type Fields = { readonly [field: string]: unknown };
export type RuntimeReport = {
  readonly summary: { readonly discoveredTests: number };
  readonly findings: readonly { readonly test: string }[];
  readonly [field: string]: unknown;
};

function isRow(value: unknown): value is FindingRow {
  return typeof value === 'object' && value !== null;
}

function rowsOf(value: unknown): FindingRow[] {
  return listOf(value).filter(isRow);
}

function isRuntimeReport(value: unknown): value is RuntimeReport {
  const findings = fieldOf(value, 'findings');
  return (
    typeof fieldOf(fieldOf(value, 'summary'), 'discoveredTests') === 'number' &&
    listOf(findings).every((finding) => typeof fieldOf(finding, 'test') === 'string')
  );
}

function structureFindings(
  entries: readonly object[],
  projectRoot: string,
  options: { hints: Fields; numberedAmongSameSource: boolean },
): FindingRow[] {
  return rowsOf(
    Reflect.apply(untypedStructureFindings, undefined, [entries, projectRoot, options]),
  );
}

function testRuntimeReport(input: {
  tests: readonly string[];
  excluded: readonly string[];
  classify: (file: string) => object;
}): RuntimeReport {
  const report: unknown = Reflect.apply(untypedTestRuntimeReport, undefined, [input]);
  if (!isRuntimeReport(report)) {
    throw new TypeError('The test runtime report has an unexpected shape');
  }
  return report;
}

function slowTestFindings(input: Fields): FindingRow[] {
  return rowsOf(Reflect.apply(untypedSlowTestFindings, undefined, [input]));
}

export { slowTestFindings, structureFindings, testRuntimeReport };
