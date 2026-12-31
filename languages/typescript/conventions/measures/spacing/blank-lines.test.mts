import { describe, expect, it } from 'vitest';
import { evidenceIn } from '../test-support/evidence-in.mts';
import { wholePolicy } from '../../../preset/test-support/policy-part.mts';
import { BLANK_LINES_CONVENTION } from './blank-lines.mts';

function vote(text: string, file = 'src/a.ts'): string | undefined {
  return BLANK_LINES_CONVENTION.measure(text, file, evidenceIn('blank-lines', text, file));
}

const PADDED = [
  "import a from 'a';",
  '',
  'export function f(b: number) {',
  '  const c = a(b);',
  '',
  '  if (c) {',
  '    return c;',
  '  }',
  '',
  '  return 0;',
  '}',
  '',
  'export const d = 1;',
].join('\n');

const COMPACT = [
  "import a from 'a';",
  'export function f(b: number) {',
  '  const c = a(b);',
  '  if (c) {',
  '    return c;',
  '  }',
  '  return 0;',
  '}',
  'export const d = 1;',
].join('\n');

describe('the blank lines convention', () => {
  it('votes padded for a file that separates its boundaries with blank lines', () => {
    expect(vote(PADDED)).toBe('padded');
  });

  it('votes compact for a file that runs its statements together', () => {
    expect(vote(COMPACT)).toBe('compact');
  });

  it('casts no vote for a file without boundaries, a declaration file or a parse error', () => {
    expect(vote('use(1);\nuse(2);')).toBeUndefined();
    expect(vote(COMPACT, 'src/a.d.ts')).toBeUndefined();
    expect(vote('const = ;')).toBeUndefined();
  });

  it('counts a comment above a statement as part of it', () => {
    const text = [
      'export function f() {',
      '  const a = 1;',
      '',
      '  // the result',
      '  return a;',
      '}',
      '',
      'export function g() {',
      '  return 2;',
      '}',
      '',
      'export function h() {',
      '  return 3;',
      '}',
    ].join('\n');
    expect(vote(text)).toBe('padded');
  });

  it('votes compact for a file that pads only some of its boundaries', () => {
    const text = [
      'export function f(b: number) {',
      '  const c = b + 1;',
      '',
      '  if (c) {',
      '    return c;',
      '  }',
      '  return 0;',
      '}',
      '',
      'export const d = 1;',
    ].join('\n');
    expect(vote(text)).toBe('compact');
  });

  it('casts no vote for a file with fewer than three boundaries', () => {
    expect(vote('export const a = 1;\n\nexport const b = 2;')).toBeUndefined();
  });

  it.each([
    [undefined, 'off'],
    ['padded', 'error'],
    ['compact', 'off'],
  ])('turns the rule on only for projects that pad their code: %s', async (blankLines, level) => {
    const conventions = { 'typescript.blankLines': blankLines };
    const entries = await wholePolicy({ policy: { conventions } });
    const levels = entries.flatMap(
      ({ rules }) => rules?.['nitpicker/require-readable-spacing'] ?? [],
    );

    expect(levels).toEqual([level]);
  });
});
