import { describe, expect, it } from 'vitest';
import { calledSpecifiers, writtenSpecifiers } from './written-specifiers.mts';

describe('specifiers written in a file', () => {
  it.each([
    ["import a from 'pkg';", 'pkg'],
    ["import 'pkg/side';", 'pkg/side'],
    ["import type { A } from 'pkg';", 'pkg'],
    ["export * from 'pkg';", 'pkg'],
    ["import a = require('pkg');", 'pkg'],
    ["const a = await import(/* webpackChunkName: 'a' */ 'pkg');", 'pkg'],
    ["const a = import(// the 'other' one\n  'pkg');", 'pkg'],
    ["const a = require?.(('pkg'));", 'pkg'],
    ['const a = import(`pkg`);', 'pkg'],
    ["type A = import('pkg').A;", 'pkg'],
  ])('finds the one in %s', (text, specifier) => {
    expect(writtenSpecifiers(text)?.has(specifier)).toBe(true);
  });

  it('leaves out strings that nothing loads', () => {
    expect(writtenSpecifiers("const a = 'pkg'; load('other');")).toEqual(new Set());
  });

  it.each(["require<A>('pkg');", String.raw`import('p\x6bg');`])(
    'does not answer for %s, which only a parser reads right',
    (text) => {
      expect(writtenSpecifiers(text)).toBeUndefined();
    },
  );
});

describe('specifiers an import() names', () => {
  it('takes those of the calls only', () => {
    const text = [
      "import a from 'static';",
      "const b = await import(/* why */ 'called');",
      'const c = import /* a * b */ (`template`);',
      "import /* ( */ 'side';",
    ].join('\n');
    expect(calledSpecifiers(text)).toEqual(new Set(['called', 'template']));
  });

  it('does not answer for an escaped name', () => {
    expect(calledSpecifiers(String.raw`import('p\x6bg');`)).toBeUndefined();
  });
});
