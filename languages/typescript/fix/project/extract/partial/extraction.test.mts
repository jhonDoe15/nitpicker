import { describe, expect, it } from 'vitest';
import { memoryExtract } from '../../test-support/program-project.mts';
import { spansOf } from '../test-support/forced.mts';
import { partialExtraction } from './extraction.mts';

function extracted(
  first: string,
  second: string,
  { engineHoles = 0, before = '', after = 'use(1);' } = {},
) {
  const source = [
    'declare const use: any;',
    'export function a(p: number, items: any) {',
    `${before}\n  // first\n${first}\n  // last\n  ${after}\n}`,
    'export function b(p: number, items: any) {',
    `${before}\n  // first\n${second}\n  // last\n  ${after}\n}`,
  ].join('\n');
  const { env, units } = memoryExtract(source);
  const [a, b] = spansOf(source, '// first', '// last');
  const runs = [
    { start: a.start + 1, end: a.end - 1 },
    { start: b.start + 1, end: b.end - 1 },
  ] as const;
  const result = partialExtraction({ units, runs, label: 'sum', engineHoles }, env);
  return result.declined ?? result.edits.map(({ text }) => text);
}

describe('partialExtraction', () => {
  it('keeps the annotation of a value the code after the run uses', () => {
    const run = '  const total: number = p;';
    expect(extracted(run, run, { after: 'use(total);' })).toEqual([
      'const total: number = sharedSumSteps(p);',
      'const total: number = sharedSumSteps(p);',
      '\n\nfunction sharedSumSteps(p: number) {\n  const total: number = p;\n  return total;\n}',
    ]);
  });

  it('takes the type of an input without an annotation from the checker', () => {
    const run = '  use(local);';
    expect(extracted(run, run, { before: 'const local = p;' })).toEqual([
      'sharedSumSteps(local);',
      'sharedSumSteps(local);',
      '\n\nfunction sharedSumSteps(local: number) {\n  use(local);\n}',
    ]);
  });

  it('accepts runs that throw the same value', () => {
    const run = '  if (p) throw items;';
    expect(extracted(run, run)).toEqual([
      'sharedSumSteps(p, items);',
      'sharedSumSteps(p, items);',
      '\n\nfunction sharedSumSteps(p: number, items: any) {\n  if (p) throw items;\n}',
    ]);
  });

  it.each([
    [
      'only the second run writes a variable declared before it',
      '  let n = 0;\n  n = 1;',
      '  let m = 0;\n  p = 1;',
      0,
      'the run writes a variable declared before it',
    ],
    ['the runs do not align', '  use(-p);', '  use(!p);', 0, 'the copies use different operators'],
    [
      'the differing values are not the ones the rule found',
      '  use(1);',
      '  use(2);',
      0,
      'the differing values do not match the ones the rule found',
    ],
  ])('declines when %s', (_name, first, second, engineHoles, problem) => {
    expect(extracted(first, second, { engineHoles })).toBe(problem);
  });
});
