import { describe, expect, it } from 'vitest';
import { coverageFindings } from './coverage-findings.mts';
import { rustComplexity, rustCrapFindings } from './rust-crap.mts';
import type { CoveredFunction } from './llvm-cov-report.mts';

const SOURCE = [
  'pub fn discounted(cents: u64, percent: u64) -> u64 {',
  '    if percent > 100 {',
  '        return 0;',
  '    }',
  '    cents - cents * percent / 100',
  '}',
];
const lineOf = (_file: string, line: number) => SOURCE[line - 1] ?? '';
const functionText = ({ start, end }: { start: number; end: number }) =>
  SOURCE.slice(start - 1, end).join('\n');

function measured(count: number, missed: number): CoveredFunction {
  return {
    file: 'src/price.rs',
    name: 'discounted',
    start: 1,
    end: 6,
    count,
    regions: [
      { line: 1, column: 1, endLine: 1, endColumn: 52, count },
      { line: 2, column: 8, endLine: 2, endColumn: 21, count },
      { line: 3, column: 16, endLine: 3, endColumn: 17, count: missed },
      { line: 5, column: 5, endLine: 5, endColumn: 34, count },
    ],
    branches: [
      { line: 2, column: 8, endLine: 2, endColumn: 21, trueCount: missed, falseCount: count },
    ],
  };
}

function summary(
  findings: readonly { rule: string; location?: { line: number } | undefined; message: string }[],
) {
  return findings.map(({ rule, location, message }) => [
    rule,
    location?.line,
    message.split('. ')[1],
  ]);
}

describe('coverageFindings', () => {
  it('reports a line with code no test reaches in a function the tests run', () => {
    expect(summary(coverageFindings([measured(2, 0)], { lineOf, branchCoverage: false }))).toEqual([
      ['changed-branch-coverage', 3, 'Not taken: `0` (line 3)'],
    ]);
  });

  it('reports a function no test runs once, at its first line', () => {
    expect(summary(coverageFindings([measured(0, 0)], { lineOf, branchCoverage: false }))).toEqual([
      ['changed-branch-coverage', 1, 'Not taken: the function never runs in the tests'],
    ]);
  });

  it('reports the way a condition never went when the toolchain measured branches', () => {
    expect(summary(coverageFindings([measured(2, 0)], { lineOf, branchCoverage: true }))).toEqual([
      ['changed-branch-coverage', 2, 'Not taken: `percent > 100` is true (line 2)'],
    ]);
  });

  it('reports nothing for a fully covered function', () => {
    expect(coverageFindings([measured(2, 1)], { lineOf, branchCoverage: true })).toEqual([]);
  });
});

describe('rustComplexity', () => {
  it('counts conditions, loops, operands of && and || and match arms after the first', () => {
    const text = [
      'fn pick(a: bool, b: bool, items: &[u8]) -> u8 {',
      '    // if this were a loop, for or while would count',
      '    let label = "if && ||";',
      '    let run = || 1;',
      '    for item in items {',
      '        if a && b || *item > 2 {',
      '            return match item { 0 => 1, 1 => 2, _ => 3 };',
      '        }',
      '    }',
      '    run()',
      '}',
    ].join('\n');

    expect(rustComplexity(text)).toBe(1 + 2 + 2 + 2);
  });
});

describe('rustCrapFindings', () => {
  it('scores a function from its complexity and the share of its regions the tests ran', () => {
    const scored = (fn: CoveredFunction) =>
      rustCrapFindings([fn], { functionText, branchCoverage: false, limit: 3 }).map(
        ({ rule, symbol, classification }) => [rule, symbol, classification],
      );

    expect(scored(measured(0, 0))).toEqual([['crap-score-limit', 'discounted', 'enforceable']]);
    expect(scored(measured(2, 1))).toEqual([]);
  });
});
