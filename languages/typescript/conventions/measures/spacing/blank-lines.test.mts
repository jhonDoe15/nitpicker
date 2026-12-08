import { describe, expect, it } from 'vitest';
import { BLANK_LINES_CONVENTION, readableSpacingLevel } from './blank-lines.mts';

function vote(text: string, file = 'src/a.ts'): string | undefined {
  return BLANK_LINES_CONVENTION.measure(text, file);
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
      'function f() {',
      '  const a = 1;',
      '',
      '  // the result',
      '  return a;',
      '}',
    ].join('\n');
    expect(vote(text)).toBe('padded');
  });

  it('turns the rule on for padded projects and by default', () => {
    expect(readableSpacingLevel({})).toBe('error');
    expect(readableSpacingLevel({ 'typescript.blankLines': 'padded' })).toBe('error');
    expect(readableSpacingLevel({ 'typescript.blankLines': 'compact' })).toBe('off');
  });
});
