import { appendAll } from '../../../../shared/lists/lists.mts';
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { hash, metricFindings } from '../../../../shared/rules/finding-parts.mts';
import { mutantFindings } from '../../../../shared/rules/test-quality/mutation.mts';
import { readGoModule } from '../execution/go-module.mts';
import { GO_MUTATION_ANALYZER_NAME } from '../go-analyzer.mts';
import {
  baselineRun,
  packagesOf,
  runMutant,
  runnersOf,
  testersOf,
  uncovered,
} from './mutation-run.mts';
import {
  changeScope,
  generateMutants,
  lineReader,
  MAX_TESTED_FILES,
  onChangedLine,
  testedFiles,
} from './mutation-scope.mts';
import { weakenedTestFindings } from './weakened-tests.mts';
import { isRow } from '../typed/row-readers.mts';
import { fieldOf, listOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import type { FindingRow, GoContext, ReportContext, RunContext } from '../go-types.mts';
import type {
  Baseline,
  ChangedResult,
  Mutant,
  MutantResult,
  MutationReport,
  Packages,
  Scope,
  Testers,
  Tested,
} from './mutation-types.mts';

type Status = { status: string; failing?: string[] };

function isResult(value: unknown): value is ChangedResult {
  return (
    typeof fieldOf(value, 'file') === 'string' &&
    typeof fieldOf(value, 'status') === 'string' &&
    typeof fieldOf(value, 'changed') === 'boolean'
  );
}

const MUTATION_REPORT = 'mutation.json';
const REPORTED = new Set(['Survived', 'NoCoverage', 'Timeout']);
const SKIPPED = 'Skipped';
const LISTED_PACKAGES = 5;

function statusOf(
  context: RunContext,
  {
    mutant,
    index,
    packages,
    testers,
    baseline,
  }: { mutant: Mutant; index: number; packages: Packages; testers: Testers; baseline: Baseline },
): Status {
  const runners = runnersOf(testers, packages, mutant.file);
  if (runners.some((name) => baseline.failing.has(name))) {
    return { status: SKIPPED, failing: runners.filter((name) => baseline.failing.has(name)) };
  }
  if (runners.length === 0 || uncovered(mutant, baseline.profile)) {
    return { status: 'NoCoverage' };
  }
  return {
    status: runMutant(context, {
      mutant,
      directory: String(index),
      packages: runners,
      seconds: baseline.seconds,
    }),
  };
}

function writeReport(context: GoContext, report: MutationReport) {
  writeFileSync(path.join(context.reportRoot, MUTATION_REPORT), JSON.stringify(report));
}

function testedMutants(
  context: GoContext,
  {
    scope,
    packages,
    mutants,
    tested,
  }: { scope: Scope; packages: Packages; mutants: readonly Mutant[]; tested: Tested },
): MutationReport {
  const baseline = baselineRun(context, {
    packages: ['./...'],
    modulePath: readGoModule(context.projectRoot)?.module,
  });
  const testers = testersOf(context);
  const results = mutants.map((mutant, index) => ({
    ...mutant,
    ...statusOf(context, { mutant, index, packages, testers, baseline }),
  }));
  const weakened =
    tested.files.length === 0
      ? []
      : weakenedTestFindings(context, {
          scope,
          results,
          seconds: baseline.seconds,
          whole: tested.files,
        });
  return {
    results: results.map((result) => ({ ...result, changed: onChangedLine(scope, result) })),
    weakened,
    capped: tested.capped,
  };
}

export function mutate(context: GoContext): void {
  if (context.snapshot === 'base') {
    writeReport(context, { results: [], weakened: [], capped: [] });
    return;
  }
  const scope = changeScope(context);
  const packages = packagesOf(context);
  const compiledFiles = new Set(packages.files.keys());
  const tested = scope.all
    ? { files: [], capped: [] }
    : testedFiles(context, { scope, compiledFiles });
  const mutants = generateMutants(context, { scope, compiledFiles, whole: tested.files });
  writeReport(
    context,
    mutants.length === 0
      ? { results: [], weakened: [], capped: tested.capped }
      : testedMutants(context, { scope, packages, mutants, tested }),
  );
}

function neutralMutants(
  results: readonly MutantResult[],
  textOf: (file: string, line: number) => string,
) {
  const counts = new Map<string, number>();
  return results.map((mutant) => {
    const base = `${mutant.function ?? ''}|${mutant.operator}|${mutant.original}→${mutant.replacement}`;
    const group = JSON.stringify([mutant.status, mutant.file, base]);
    const occurrence = (counts.get(group) ?? 0) + 1;
    counts.set(group, occurrence);
    const text = textOf(mutant.file, mutant.line);
    return {
      path: mutant.file,
      identity: `${base}#${String(occurrence)}`,
      status: mutant.status,
      label: mutant.operator,
      line: mutant.line,
      column: mutant.column,
      original: mutant.original,
      replacement: mutant.replacement,
      ...(mutant.function === undefined ? {} : { symbol: mutant.function }),
      ...(text === '' ? {} : { anchor: `${mutant.original}→${mutant.replacement}|${hash(text)}` }),
    };
  });
}

function skippedFinding(skipped: readonly MutantResult[]): FindingRow {
  const failing = [...new Set(skipped.flatMap(({ failing = [] }) => failing))].toSorted(
    (left, right) => left.localeCompare(right),
  );
  const shown = failing.slice(0, LISTED_PACKAGES).join(', ');
  const more =
    failing.length > LISTED_PACKAGES ? ` and ${String(failing.length - LISTED_PACKAGES)} more` : '';
  return {
    tool: GO_MUTATION_ANALYZER_NAME,
    rule: 'mutation-skipped',
    path: '.',
    identity: 'mutation-skipped:failing-tests',
    message: `Mutation testing skipped ${String(skipped.length)} ${skipped.length === 1 ? 'mutant' : 'mutants'}: the tests of ${shown}${more} fail. Fix the tests and rerun.`,
    classification: 'descriptive',
  };
}

function cappedFinding(capped: readonly string[]): FindingRow {
  const named = capped.slice(0, LISTED_PACKAGES).join(', ');
  const more =
    capped.length > LISTED_PACKAGES ? ` and ${String(capped.length - LISTED_PACKAGES)} more` : '';
  return {
    tool: GO_MUTATION_ANALYZER_NAME,
    rule: 'tested-modules-capped',
    path: capped[0] ?? '.',
    identity: `tested-modules-capped|${hash(capped.join('\n'))}`,
    message: `The changed tests sit next to more than ${String(MAX_TESTED_FILES)} files, so weaker tests were not checked in ${named}${more}. Run \`nitpicker --all\` to mutate every file.`,
    classification: 'descriptive',
  };
}

function addSummaries(findings: FindingRow[], results: readonly ChangedResult[]) {
  const counts = new Map<string, number>();
  for (const { status, changed } of results) {
    if (changed) {
      counts.set(status, (counts.get(status) ?? 0) + 1);
    }
  }
  for (const [status, value] of counts) {
    appendAll(
      findings,
      metricFindings({
        analyzerName: GO_MUTATION_ANALYZER_NAME,
        rule: 'mutation-summary',
        path: '.',
        identity: `status:${status}`,
        message: `${status} mutants`,
        metricName: status,
        value,
        symbol: undefined,
        line: undefined,
      }),
    );
  }
}

export function readMutationFindings(context: ReportContext): FindingRow[] {
  const report = parseJson(readFileSync(path.join(context.reportRoot, MUTATION_REPORT), 'utf8'));
  const results = listOf(fieldOf(report, 'results')).filter(isResult);
  const weakened = listOf(fieldOf(report, 'weakened')).filter(isRow);
  const capped = textsOf(fieldOf(report, 'capped'));
  const reported = results.filter(({ status, changed }) => REPORTED.has(status) && changed);
  const skipped = results.filter(({ status }) => status === SKIPPED);
  const findings: FindingRow[] = [
    ...listOf(
      mutantFindings(neutralMutants(reported, lineReader(context.projectRoot)), {
        tool: GO_MUTATION_ANALYZER_NAME,
      }),
    ).filter(isRow),
    ...weakened,
    ...(skipped.length === 0 ? [] : [skippedFinding(skipped)]),
    ...(capped.length === 0 ? [] : [cappedFinding(capped)]),
  ];
  addSummaries(findings, results);
  return findings;
}
