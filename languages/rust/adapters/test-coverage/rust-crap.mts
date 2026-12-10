import { ingestCrapRows } from '../../../../shared/ingest/lizard-crap.mts';
import type { CoveredFunction } from './llvm-cov-report.mts';
import type { FindingRow } from '../rust-types.mts';

type FunctionText = (fn: { file: string; start: number; end: number }) => string;

const FULL = 100;
const LITERALS_AND_COMMENTS =
  /\/\/[^\n]*|\/\*[\s\S]*?\*\/|r(#*)"[\s\S]*?"\1|b?"(?:\\.|[^"\\])*"|b?'(?:\\.|[^'\\])'/gu;
const DECISIONS = /\b(?:if|while|for)\b/gu;
const MATCH = /\bmatch\b/gu;
const ARM = /=>/gu;
const LOGICAL = /(?<=[\w)\]'"]\s*)(?:&&|\|\|)/gu;

function countOf(text: string, pattern: RegExp): number {
  return text.match(pattern)?.length ?? 0;
}

/**
 * The cyclomatic complexity of a Rust function from its text: one, plus each `if`, `while` and
 * `for`, each `&&` and `||` between two operands, and each `match` arm after the first. Comments
 * and literals are left out first. `?` is not counted: it hands an error back, it does not pick
 * between two ways through the function.
 */
export function rustComplexity(text: string): number {
  const code = text.replaceAll(LITERALS_AND_COMMENTS, ' ');
  const arms = Math.max(0, countOf(code, ARM) - countOf(code, MATCH));
  return 1 + countOf(code, DECISIONS) + countOf(code, LOGICAL) + arms;
}

function share(covered: number, total: number): number {
  return total === 0 ? FULL : (covered / total) * FULL;
}

function coverageOf(fn: CoveredFunction, branchCoverage: boolean): number {
  const regions = share(fn.regions.filter(({ count }) => count > 0).length, fn.regions.length);
  if (!branchCoverage) {
    return regions;
  }
  const outcomes = fn.branches.flatMap(({ trueCount, falseCount }) => [trueCount, falseCount]);
  return Math.min(regions, share(outcomes.filter((count) => count > 0).length, outcomes.length));
}

/**
 * CRAP scores of the measured functions: complexity from the source, coverage from the share of
 * code regions the tests ran (and of branch outcomes, when the toolchain measured branches).
 */
export function rustCrapFindings(
  functions: readonly CoveredFunction[],
  {
    functionText,
    branchCoverage,
    limit,
  }: { functionText: FunctionText; branchCoverage: boolean; limit?: number | undefined },
): FindingRow[] {
  const rows = functions.map((fn) => ({
    ccn: rustComplexity(functionText(fn)),
    file: fn.file,
    name: fn.name,
    longName: fn.name,
    start: fn.start,
    end: fn.end,
    numberedAmongSameSource: true,
    fn,
  }));
  return ingestCrapRows(rows, { limit, sourceText: functionText }, (row) => ({
    name: row.name,
    coverage: coverageOf(row.fn, branchCoverage),
  })).findings;
}
