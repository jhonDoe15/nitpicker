import { describe, expect, it } from 'vitest';
import { probed } from '../../test-support/probe-calls.mts';
import { importingDefault, importingName } from '../imports.mts';
import { placed } from '../placement.mts';
import { rewritten, type TextEdit } from '../text.mts';

const request = { sources: ['pkg'], name: 'run', sites: [] };

describe('import edits that are not offered', () => {
  it.each([
    ['', request],
    ['const a = 1;', { ...request, sources: [] }],
  ])('offers none for %s', (code, wanted) => {
    const edits = probed({ code, selector: 'Program' }, (context) =>
      importingName(context.sourceCode, context.sourceCode.ast, wanted),
    );
    expect(edits).toStrictEqual([undefined]);
  });

  it('imports no default into a script', () => {
    const source = { code: 'run();', selector: 'Program', sourceType: 'script' } as const;
    const edits = probed(source, (context) =>
      importingDefault(context.sourceCode, context.sourceCode.ast, request),
    );
    expect(edits).toStrictEqual([undefined]);
  });
});

describe('placing text where a node was', () => {
  it.each([
    ['a = mark;', 'new'],
    ['mark = a;', '(new)'],
    ['a + mark;', '(new)'],
  ])('writes %s as %s', (code, expected) => {
    const texts = probed({ code, selector: 'Identifier[name="mark"]' }, (_context, node) =>
      placed(node, 'new'),
    );
    expect(texts).toStrictEqual([expected]);
  });
});

describe('rewriting a region', () => {
  const edit = (start: number, end: number): TextEdit => ({ range: [start, end], text: '-' });

  it('applies separate edits in source order', () => {
    expect(rewritten('abcdef', [0, 6], [edit(4, 5), edit(1, 2)])).toBe('a-cd-f');
  });

  it.each([
    ['overlapping edits', [edit(1, 3), edit(2, 4)]],
    ['an edit outside the region', [edit(5, 9)]],
  ])('refuses %s', (_name, edits) => {
    expect(rewritten('abcdef', [0, 6], edits)).toBeUndefined();
  });
});
