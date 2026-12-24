import { describe, expect, it } from 'vitest';
import type { FunctionEntry } from '../../crap-types.mts';
import { coverageForMethods } from '../attribution.mts';

const span = (startLine: number, startColumn: number, endLine: number, endColumn: number) => ({
  startLine,
  startColumn,
  endLine,
  endColumn,
});

const method = (bodySpan: ReturnType<typeof span>, startLine = bodySpan.startLine) => ({
  bodySpan,
  startLine,
  functionName: 'run',
  expectsStatementCoverage: true,
  expectsBranchCoverage: false,
});

const DECLARATION = span(1, 0, 1, 20);

const declared = (extra: Partial<FunctionEntry>): FunctionEntry => ({
  span: DECLARATION,
  spanSource: 'decl',
  ...extra,
});

const measured = (functions: readonly FunctionEntry[]) =>
  coverageForMethods(
    [method(span(2, 2, 4, 3), 1)],
    {
      statements: [
        { span: span(1, 5, 1, 10), hits: 1 },
        { span: span(3, 0, 3, 5), hits: 0 },
      ],
      branches: [],
      functions,
    },
    undefined,
  ).map(({ coverage }) => coverage.coverage);

const percentOf = (percent: number) => ({ percent, status: 'measured', unknownReason: undefined });

describe('matching a method to the function map by its declaration', () => {
  it.each([
    ['an unnamed entry starting on its line', {}, 100],
    ['an anonymous placeholder name', { name: '(anonymous_0)' }, 100],
    [
      'its own name and declaration line',
      { name: 'run', declarationStart: { line: 1, column: 9 } },
      100,
    ],
    ['another name', { name: 'other' }, 0],
    ['another declaration line', { declarationStart: { line: 9, column: 0 } }, 0],
  ])('matches %s', (_case, extra, percent) => {
    expect(measured([declared(extra)])).toEqual([percentOf(percent)]);
  });

  it('reports a conflict when two entries declare the method', () => {
    const twin = declared({ span: span(1, 0, 1, 30) });

    expect(measured([declared({}), twin])).toEqual([
      { percent: undefined, status: 'unknown', unknownReason: 'fnmap_conflict' },
    ]);
  });
});

describe('attributing coverage to methods', () => {
  it('gives a unit to the innermost method and drops one outside every method', () => {
    const coverages = coverageForMethods(
      [method(span(3, 0, 5, 0)), method(span(1, 0, 10, 0))],
      {
        statements: [
          { span: span(4, 0, 4, 5), hits: 1 },
          { span: span(8, 0, 8, 5), hits: 0 },
          { span: span(20, 0, 20, 5), hits: 0 },
        ],
        branches: [],
        functions: [],
      },
      undefined,
    );

    expect(coverages.map(({ coverage }) => coverage.coverage)).toEqual([
      percentOf(100),
      percentOf(0),
    ]);
  });

  it('says which coverage a method expects when its file has none', () => {
    const coverages = coverageForMethods(
      [
        {
          ...method(span(1, 0, 2, 0)),
          expectsStatementCoverage: false,
          expectsBranchCoverage: true,
        },
      ],
      undefined,
      'file_unmatched',
    );
    const unknown = { percent: undefined, status: 'unknown', unknownReason: 'file_unmatched' };

    expect(coverages.map(({ coverage }) => coverage)).toEqual([
      {
        coverage: unknown,
        statementCoverage: {
          percent: undefined,
          status: 'structural_na',
          unknownReason: undefined,
        },
        branchCoverage: unknown,
      },
    ]);
  });
});
