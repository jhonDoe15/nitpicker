import { describe, expect, it } from 'vitest';
import { canonicalString, delimitedEnd } from './string-literals.mts';
import type { StringKind } from '../typed/source-types.mts';

const PLAIN: StringKind = { multiline: false, escapes: true, close: '"' };
const RAW: StringKind = { ...PLAIN, escapes: false };
const FORMATTED: StringKind = { ...PLAIN, interpolation: '{', doubledBraces: true };
const TEMPLATE: StringKind = {
  multiline: true,
  escapes: true,
  close: '`',
  interpolation: '${',
  template: true,
};
const BLOCK: StringKind = { multiline: true, escapes: false, close: '"""', block: true };

describe('the end of a string literal', () => {
  it('stops after the closing delimiter and skips escaped characters', () => {
    expect(delimitedEnd('a\\"b"c', 0, PLAIN)).toBe(5);
    expect(delimitedEnd('a\\"b"c', 0, RAW)).toBe(3);
  });

  it('stops at the end of the line unless the string spans lines', () => {
    expect(delimitedEnd('abc\ndef"', 0, PLAIN)).toBe(3);
    expect(delimitedEnd('abc\ndef"', 0, { ...PLAIN, multiline: true })).toBe(8);
  });

  it('runs to the end of the text when the string is not closed', () => {
    expect(delimitedEnd('abc', 0, PLAIN)).toBe(3);
  });

  it('steps over an interpolation, its nested strings and a doubled brace', () => {
    expect(delimitedEnd('a{d["k}"]}b"c', 0, FORMATTED)).toBe(12);
    expect(delimitedEnd('a{{b"c', 0, FORMATTED)).toBe(5);
    expect(delimitedEnd('a{{b"c', 0, { ...PLAIN, interpolation: '{' })).toBe(6);
  });

  it('stops at a line end inside an interpolation unless the string spans lines', () => {
    expect(delimitedEnd('a{x\ny}"', 0, FORMATTED)).toBe(3);
    expect(delimitedEnd(`a\${x\ny}\``, 1, TEMPLATE)).toBe(8);
  });

  it('reads a template inside a template interpolation', () => {
    const text = `\${\`in \${y} "q"\`} z\`rest`;

    expect(delimitedEnd(text, 0, TEMPLATE)).toBe(text.indexOf('rest'));
  });
});

describe('the canonical form of a string literal', () => {
  const literal = (raw: string, prefix: string, kind: StringKind) =>
    canonicalString(raw, { raw, prefix, opener: kind.close, kind });

  it('drops the escape of a quote and keeps every other escape', () => {
    expect(literal(String.raw`"a\'b\"c\n"`, '', PLAIN)).toBe(String.raw`"a'b"c\n"`);
  });

  it('keeps the escapes of a raw string and a block string and sorts the prefix', () => {
    expect(literal(String.raw`bR"a\'b"`, 'bR', PLAIN)).toBe(String.raw`br"a\'b"`);
    expect(literal(String.raw`"""a\'b"""`, '', BLOCK)).toBe(String.raw`"""a\'b"""`);
  });

  it('marks a string that is never closed', () => {
    expect(literal('u"abc', 'u', PLAIN)).toBe('"abc\0');
    expect(literal('"', '', PLAIN)).toBe('"\0');
  });
});
