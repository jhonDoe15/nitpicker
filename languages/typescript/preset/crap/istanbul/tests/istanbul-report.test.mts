import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTemporaryProjects } from '../../../test-support/temporary-projects.mts';
import { normalizePathForMatch, parseCoverageReport } from '../istanbul-report.mts';
import { MAX_COLUMN } from '../spans.mts';

const { projectWith: project } = useTemporaryProjects('nitpicker-istanbul-report-');

const location = (line: number) => ({
  start: { line, column: 0 },
  end: { line, column: 5 },
});
const span = (line: number) => ({ startLine: line, startColumn: 0, endLine: line, endColumn: 5 });

function parse(text: string) {
  const root = project({ 'coverage.json': text });
  const report = parseCoverageReport(path.join(root, 'coverage.json'), root);
  return { root, report };
}

const coverageOf = (entry: object) => [
  ...(parse(JSON.stringify({ 'a.ts': entry })).report?.values() ?? []),
];

const EMPTY = { statements: [], branches: [], functions: [] };

describe('parsing an istanbul report', () => {
  it.each([[[0, 2]], [[2, 0]]])(
    'keeps the most hits of one statement span reported as %j',
    (hits) => {
      const [first, second] = hits;

      expect(
        coverageOf({
          statementMap: { 0: location(1), 1: location(1) },
          s: { 0: first, 1: second },
        }),
      ).toEqual([{ ...EMPTY, statements: [{ span: span(1), hits: 2 }] }]);
    },
  );

  it('drops statements without a usable span or hit count and a map that is not an object', () => {
    const statements = { statementMap: { 0: location(1), 1: 'gone' }, s: { 1: 1 } };

    expect([coverageOf(statements), coverageOf({ statementMap: 'none', s: {} })]).toEqual([
      [EMPTY],
      [EMPTY],
    ]);
  });

  it.each([
    [
      [0, 1],
      [1, 0, 3],
      [1, 1, 3],
    ],
    [[1, 0, 1], [0], [1, 0, 1]],
  ])('merges the arms of one branch span hit %j and %j', (first, second, merged) => {
    const branch = { loc: location(1) };

    expect(coverageOf({ branchMap: { 0: branch, 1: branch }, b: { 0: first, 1: second } })).toEqual(
      [{ ...EMPTY, branches: [{ span: span(1), hits: merged }] }],
    );
  });

  it('places a branch at its loc, else its first usable location, else its line', () => {
    const branches = {
      0: { locations: ['none', location(2)] },
      1: { locations: 'none', line: 3 },
      2: {},
      3: 'not a branch',
      4: { loc: location(4) },
      5: { loc: location(5) },
    };
    const hits = { 0: [1], 1: [1], 2: [1], 3: [1], 4: 'none', 5: ['x'] };

    expect(coverageOf({ branchMap: branches, b: hits })).toEqual([
      {
        ...EMPTY,
        branches: [
          { span: span(2), hits: [1] },
          { span: { startLine: 3, startColumn: 0, endLine: 3, endColumn: MAX_COLUMN }, hits: [1] },
        ],
      },
    ]);
  });

  it('names a file by its path, else its key, and skips entries with neither', () => {
    const { root, report } = parse(
      JSON.stringify({ first: { path: 'src/a.ts' }, 'src/b.ts': {}, '': {}, c: 'not an entry' }),
    );

    expect([...(report?.keys() ?? [])]).toEqual(
      ['src/a.ts', 'src/b.ts'].map((file) => normalizePathForMatch(path.join(root, file))),
    );
  });

  it.each([
    ['[1]', new Map()],
    ['{', undefined],
  ])('reads the report %s', (text, report) => {
    expect(parse(text).report).toEqual(report);
  });
});
