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
const FUNCTION_NAME = 'discounted';
const BRANCH_RULE = 'changed-branch-coverage';
const lineOf = (_file: string, line: number) => SOURCE[line - 1] ?? '';
const functionText = ({ start, end }: { start: number; end: number }) =>
  SOURCE.slice(start - 1, end).join('\n');

function measured(count: number, missed: number): CoveredFunction {
  return {
    file: 'src/price.rs',
    name: FUNCTION_NAME,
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
  it.each([
    [
      'a line with code no test reaches in a function the tests run',
      { runs: 2, branchCoverage: false },
      [BRANCH_RULE, 3, 'Not taken: `0` (line 3)'],
    ],
    [
      'a function no test runs once, at its first line',
      { runs: 0, branchCoverage: false },
      [BRANCH_RULE, 1, 'Not taken: the function never runs in the tests'],
    ],
    [
      'the way a condition never went when the toolchain measured branches',
      { runs: 2, branchCoverage: true },
      [BRANCH_RULE, 2, 'Not taken: `percent > 100` is true (line 2)'],
    ],
  ])('reports %s', (_name, { runs, branchCoverage }, expected) => {
    expect(summary(coverageFindings([measured(runs, 0)], { lineOf, branchCoverage }))).toEqual([
      expected,
    ]);
  });

  it('reports nothing for a fully covered function', () => {
    expect(coverageFindings([measured(2, 1)], { lineOf, branchCoverage: true })).toEqual([]);
  });
});

const WIDE_SOURCE = [
  'fn run(x: u8) {',
  '    call_something_with_a_very_long_name(first_argument, second_argument);',
  '    match x {',
  '        1 => 2,',
  '    }',
  '}',
];
const wideLineOf = (_file: string, line: number) => WIDE_SOURCE[line - 1] ?? '';

function wide(regions: CoveredFunction['regions'], branches: CoveredFunction['branches'] = []) {
  return { file: 'src/run.rs', name: 'run', start: 1, end: 6, count: 1, regions, branches };
}

describe('coverageFindings snippets and branches', () => {
  it('shortens a long snippet and ends a multi-line region at its first line', () => {
    const regions = [
      { line: 2, column: 5, endLine: 2, endColumn: 75, count: 0 },
      { line: 3, column: 5, endLine: 5, endColumn: 6, count: 0 },
    ];

    const findings = coverageFindings([wide(regions)], {
      lineOf: wideLineOf,
      branchCoverage: false,
    });

    expect(findings.map(({ message }) => message.split('. ')[1])).toEqual([
      'Not taken: `call_something_with_a_very_long_name(fir…` (line 2)',
      'Not taken: `match x {` (line 3)',
    ]);
  });

  it('reports the way a condition never went false', () => {
    const branches = [
      { line: 3, column: 5, endLine: 3, endColumn: 14, trueCount: 2, falseCount: 0 },
    ];

    const findings = coverageFindings([wide([], branches)], {
      lineOf: wideLineOf,
      branchCoverage: true,
    });

    expect(findings.map(({ message }) => message.split('. ')[1])).toEqual([
      'Not taken: `match x {` is false (line 3)',
    ]);
  });

  it('numbers the findings of two conditions on one line', () => {
    const branches = [
      { line: 2, column: 5, endLine: 2, endColumn: 20, trueCount: 0, falseCount: 1 },
      { line: 2, column: 22, endLine: 2, endColumn: 40, trueCount: 0, falseCount: 1 },
    ];

    const findings = coverageFindings([wide([], branches)], {
      lineOf: wideLineOf,
      branchCoverage: true,
    });

    const [first, second] = findings.map(({ identity }) => identity);
    expect([findings.length, second]).toEqual([2, `${String(first)}#2`]);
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

    expect(scored(measured(0, 0))).toEqual([['crap-score-limit', FUNCTION_NAME, 'enforceable']]);
    expect(scored(measured(2, 1))).toEqual([]);
  });

  it('scores the branch outcomes the tests took when the toolchain measured branches', () => {
    const scored = (fn: CoveredFunction) =>
      rustCrapFindings([fn], { functionText, branchCoverage: true, limit: 2.2 }).map(
        ({ rule, symbol }) => [rule, symbol],
      );

    expect(scored(measured(2, 0))).toEqual([['crap-score-limit', FUNCTION_NAME]]);
    expect(scored({ ...measured(2, 0), branches: [] })).toEqual([]);
  });
});
