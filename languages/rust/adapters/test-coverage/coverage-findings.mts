import { branchCoverageFindings } from '../../../../shared/rules/test-quality/branch-coverage.mts';
import { hashIdentity } from '../../../../shared/ingest/report-records.mts';
import { formatAgnosticText } from '../../../../shared/source-text/format-tokens.mts';
import type { BranchRegion, CoveredFunction, Region } from './llvm-cov-report.mts';
import type { FindingRow } from '../rust-types.mts';

type LineOf = (file: string, line: number) => string;
type Measured = {
  readonly path: string;
  readonly line: number;
  readonly key: string;
  readonly anchor: string;
  readonly percent: number;
  readonly arms: readonly string[];
  readonly symbol: string;
};

const TOOL = 'coverage';
const SNIPPET_LIMIT = 40;
const FULL = 100;
const NEVER_RUNS = 'the function never runs in the tests';

function snippet(
  lineOf: LineOf,
  file: string,
  { line, column, endLine, endColumn }: Omit<Region, 'count'>,
) {
  const text = lineOf(file, line);
  const end = endLine === line ? endColumn - 1 : text.length;
  const shown = text
    .slice(column - 1, end)
    .replaceAll(/\s+/gu, ' ')
    .trim();
  const points = Array.from(shown);
  return points.length > SNIPPET_LIMIT ? `${points.slice(0, SNIPPET_LIMIT).join('')}…` : shown;
}

function entry(
  fn: CoveredFunction,
  lineOf: LineOf,
  { line, percent, arms }: Pick<Measured, 'line' | 'percent' | 'arms'>,
): Measured {
  const source = formatAgnosticText(lineOf(fn.file, line), fn.file);
  return {
    path: fn.file,
    line,
    key: hashIdentity('region-source', [fn.name, source]),
    anchor: hashIdentity('region-source', [source]),
    percent,
    arms,
    symbol: fn.name,
  };
}

function regionEntries(fn: CoveredFunction, lineOf: LineOf): Measured[] {
  const byLine = Map.groupBy(fn.regions, ({ line }) => line);
  return [...byLine].flatMap(([line, regions]) => {
    const missed = regions.filter(({ count }) => count === 0);
    if (missed.length === 0) {
      return [];
    }
    const arms = missed.map(
      (region) => `\`${snippet(lineOf, fn.file, region)}\` (line ${String(line)})`,
    );
    const percent = ((regions.length - missed.length) / regions.length) * FULL;
    return [entry(fn, lineOf, { line, percent, arms })];
  });
}

function branchArms(branch: BranchRegion, label: string): string[] {
  return [
    ...(branch.trueCount === 0 ? [`${label} is true (line ${String(branch.line)})`] : []),
    ...(branch.falseCount === 0 ? [`${label} is false (line ${String(branch.line)})`] : []),
  ];
}

function branchEntries(fn: CoveredFunction, lineOf: LineOf): Measured[] {
  return fn.branches.flatMap((branch) => {
    const arms = branchArms(branch, `\`${snippet(lineOf, fn.file, branch)}\``);
    const percent = ((2 - arms.length) / 2) * FULL;
    return arms.length === 0 ? [] : [entry(fn, lineOf, { line: branch.line, percent, arms })];
  });
}

/**
 * Coverage findings of the project's functions. A function no test runs is one finding at its
 * first line. In a function the tests run, each line with code no test reaches is a finding, or,
 * when the toolchain measured branches, each condition that never went one of its two ways.
 */
export function coverageFindings(
  functions: readonly CoveredFunction[],
  { lineOf, branchCoverage }: { lineOf: LineOf; branchCoverage: boolean },
): FindingRow[] {
  const measured = functions.flatMap((fn) => {
    if (fn.count === 0) {
      return [entry(fn, lineOf, { line: fn.start, percent: 0, arms: [NEVER_RUNS] })];
    }
    return branchCoverage ? branchEntries(fn, lineOf) : regionEntries(fn, lineOf);
  });
  return branchCoverageFindings(measured, {
    tool: TOOL,
    identify: (key: string, occurrence: number) =>
      occurrence === 1 ? key : `${key}#${String(occurrence)}`,
  });
}
