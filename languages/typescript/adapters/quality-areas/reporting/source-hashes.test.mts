import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { hash } from '../../../../../shared/rules/finding-parts.mts';
import type { BranchMapEntry, Span } from '../typed/reporting.mts';
import {
  describeUncoveredArms,
  readProjectSource,
  reportOf,
  sourceSnippet,
  withBranchSourceHashes,
  withFunctionSourceHashes,
  withMutationSourceHashes,
} from './source-hashes.mts';

const tree = scratchTrees('source-hashes-');

function span(start: number, end: number): Span {
  return { start: { line: 1, column: start }, end: { line: 1, column: end } };
}

describe('the names of uncovered arms', () => {
  it.each<readonly [string, BranchMapEntry, string, readonly string[]]>([
    [
      'both arms of an if',
      { type: 'if', locations: [span(0, 1), span(2, 3)] },
      'if (a) b;',
      ['the true arm of the if at 1:1', 'the false arm of the if (or its else) at 1:3'],
    ],
    [
      'both arms of a ternary',
      { type: 'cond-expr', locations: [span(4, 5), span(8, 9)] },
      'a ? b : c',
      ['the true arm of the ?: at 1:5', 'the false arm of the ?: at 1:9'],
    ],
    [
      'both sides of a logical expression',
      { type: 'binary-expr', locations: [span(0, 1), span(5, 6)] },
      'a || b',
      ['the left side of || at 1:1', 'the right side of || at 1:6'],
    ],
    [
      'sides with no operator between them',
      { type: 'binary-expr', locations: [span(0, 1), span(2, 3)] },
      'a b',
      [
        'the left side of the logical expression at 1:1',
        'the right side of the logical expression at 1:3',
      ],
    ],
    [
      'a switch case and a default value',
      { type: 'switch', locations: [span(0, 4)] },
      'case 1:',
      ['a switch case at 1:1'],
    ],
    [
      'a default argument',
      { type: 'default-arg', locations: [span(0, 1)] },
      'x',
      ['the default value at 1:1'],
    ],
    ['an unknown kind', { locations: [span(0, 1)] }, 'x', ['a branch arm at 1:1']],
  ])('name %s', (_, branch, source, expected) => {
    expect(
      describeUncoveredArms(
        branch,
        (branch.locations ?? []).map(() => 0),
        source,
      ),
    ).toEqual(expected);
  });

  it('places an arm without its own position at the branch, or at ? when there is none', () => {
    expect([
      describeUncoveredArms({ type: 'binary-expr', loc: span(6, 9) }, [0], 'x'),
      describeUncoveredArms({ type: 'if', locations: [{ start: {} }] }, [0], 'x'),
      describeUncoveredArms({ type: 'if' }, undefined, 'x'),
      describeUncoveredArms({ type: 'if' }, [1], 'x'),
    ]).toEqual([
      ['the left side of the logical expression at 1:7'],
      ['the true arm of the if at ?:1'],
      [],
      [],
    ]);
  });

  it('hints at a value when the default clause has no known end', () => {
    const branch = { type: 'switch', locations: [{ start: { line: 1, column: 0 } }] };

    expect(describeUncoveredArms(branch, [0], 'default:')).toEqual([
      'the default case at 1:1 (pass a value that no case lists)',
    ]);
  });
});

describe('source paths and reports that are refused', () => {
  it('refuses a report that is not an object', () => {
    expect(() => reportOf(3, 'function')).toThrow('The function report is not an object');
  });

  it('refuses a source outside the project', () => {
    const root = tree({ 'a.ts': '' });

    expect(() => readProjectSource(root, '../a.ts')).toThrow(
      'Analyzer source path must stay within the project: ../a.ts',
    );
  });
});

describe('the source snippet of a mutant', () => {
  const source = 'const a = 1;\nconst b = 2;\nconst c = 3;';
  const at = (line: number, column: number) => ({ line, column });

  it('cuts one line or several', () => {
    expect([
      sourceSnippet(source, { start: at(1, 7), end: at(1, 8) }),
      sourceSnippet(source, { start: at(1, 7), end: at(3, 6) }),
    ]).toEqual(['a', 'a = 1;\nconst b = 2;\nconst']);
  });

  it('is absent when the position is missing, not whole or outside the file', () => {
    expect(
      [
        undefined,
        { end: at(1, 1) },
        { start: at(1, 1) },
        { start: at(1.5, 1), end: at(2, 1) },
        { start: at(1, 1), end: at(2.5, 1) },
        { start: at(9, 1), end: at(9, 2) },
        { start: at(1, 1), end: at(9, 2) },
      ].map((location) => sourceSnippet(source, location)),
    ).toEqual(Array.from({ length: 7 }, () => undefined));
  });
});

describe('the source hashes of reports with parts left out', () => {
  const root = () => tree({ 'src/a.ts': 'export function f() {\n  return 1;\n}\n' });

  it('keeps empty reports empty', () => {
    const project = root();

    expect([
      withFunctionSourceHashes({}, project),
      withMutationSourceHashes({}, project),
      withMutationSourceHashes({ files: { 'src/a.ts': {} } }, project),
      withBranchSourceHashes({}, project),
    ]).toEqual([{ functions: [] }, { files: {} }, { files: { 'src/a.ts': { mutants: [] } } }, {}]);
  });

  it('gives a function without lines only the hash of no text', () => {
    const report = withFunctionSourceHashes(
      { functions: [{ source: 'src/a.ts', function: 'f' }] },
      root(),
    );

    expect(report.functions).toEqual([{ source: 'src/a.ts', function: 'f', sourceHash: hash('') }]);
  });

  it('leaves a function that needs no hash as it was', () => {
    const functions = ['f', 'g'].map((name) => ({ source: 'src/a.ts', function: name, start: 1 }));
    const report = withFunctionSourceHashes(
      { functions },
      root(),
      (entry) => entry.function === 'g',
    );

    expect(report.functions?.[0]).toEqual(functions[0]);
    expect(report.functions?.[1]?.sourceHash).toMatch(/^[0-9a-f]{24}$/u);
  });

  it('describes a file without branches', () => {
    const report = withBranchSourceHashes({ 'src/a.ts': {} }, root());

    expect(report['src/a.ts']).toEqual({
      branchSourceHashes: {},
      uncoveredArms: {},
      branchFunctions: {},
    });
  });
});
