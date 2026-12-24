import { describe, expect, it } from 'vitest';
import { parseIni } from '../ini-parser.mts';

function entries(text: string) {
  return [...parseIni(text)].map(([section, options]) => [section, Object.fromEntries(options)]);
}

describe('parsing a coverage or mutmut ini file', () => {
  it.each([
    ['an option before the first section', 'a = 1\n[s]\nb = 2', { b: '2' }],
    ['a line without a separator', '[s]\nflag\nb = 2', { b: '2' }],
    ['an indented line before any option', '[s]\n  a = 1\nb = 2', { b: '2' }],
    ['a line that starts with a separator', '[s]\n=1\n:2\nb = 2', { b: '2' }],
    ['comment lines and inline comments', '[s]\n# a = 1\n; c = 3\nb = 2 # two', { b: '2' }],
  ])('ignores %s', (_, text, options) => {
    expect(entries(text)).toEqual([['s', options]]);
  });

  it('continues a value over indented lines and forgets the option at the next section', () => {
    expect(entries('[one]\r\nkey: a\r\n  b\r\n\tc\r\n[two]\r\n  d\r\n')).toEqual([
      ['one', { key: 'a\nb\nc' }],
      ['two', {}],
    ]);
  });
});
