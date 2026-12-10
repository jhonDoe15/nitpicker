import { describe, expect, it } from 'vitest';
import { coveredFunctions } from './llvm-cov-report.mts';

const SOURCE = [
  'pub fn discounted(cents: u64, percent: u64) -> u64 {',
  '    if percent > 100 {',
  '        return 0;',
  '    }',
  '    [cents].iter().map(|c| c * 2).sum()',
  '}',
];

function report(functions: readonly object[]): string {
  return JSON.stringify({ data: [{ files: [], functions }], type: 'llvm.coverage.json.export' });
}

function fn(
  name: string,
  count: number,
  regions: readonly number[][],
  file = '/work/src/price.rs',
) {
  return { name, count, filenames: [file], regions, branches: [] };
}

const lineOf = (_file: string, line: number) => SOURCE[line - 1] ?? '';

describe('coveredFunctions', () => {
  it('merges the builds of a generic function and folds a closure into its function', () => {
    const outer = [
      [1, 1, 1, 52, 2, 0, 0, 0],
      [2, 8, 2, 21, 2, 0, 0, 0],
      [3, 16, 3, 17, 0, 0, 0, 0],
      [3, 16, 3, 17, 9, 1, 0, 0],
      [5, 5, 5, 40, 2, 0, 0, 0],
      [5, 41, 6, 1, 2, 0, 0, 3],
      [6, 1, 6, 2, 2, 0, 0, 0],
    ];
    const functions = coveredFunctions(
      report([
        fn('_RNv_a', 2, outer),
        fn('_RNv_b', 1, outer),
        fn('_RNv_closure', 0, [[5, 24, 5, 33, 0, 0, 0, 0]]),
        fn('_RNv_std', 3, [[1, 1, 2, 1, 3, 0, 0, 0]], '/rustc/std/lib.rs'),
      ]),
      { projectRoot: '/work', lineOf },
    );

    expect(functions).toEqual([
      {
        file: 'src/price.rs',
        name: 'discounted',
        start: 1,
        end: 6,
        count: 3,
        regions: [
          { line: 1, column: 1, endLine: 1, endColumn: 52, count: 4 },
          { line: 2, column: 8, endLine: 2, endColumn: 21, count: 4 },
          { line: 3, column: 16, endLine: 3, endColumn: 17, count: 0 },
          { line: 5, column: 5, endLine: 5, endColumn: 40, count: 4 },
          { line: 6, column: 1, endLine: 6, endColumn: 2, count: 4 },
          { line: 5, column: 24, endLine: 5, endColumn: 33, count: 0 },
        ],
        branches: [],
      },
    ]);
  });
});
