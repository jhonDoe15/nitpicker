import { describe, expect, it } from 'vitest';
import { maskKotlinSource } from '../../../../source/kotlin/kotlin-literals.mts';

describe('maskKotlinSource', () => {
  it.each([
    ['a raw string nobody closes', 'val a = """open', 'val a = "\u00010\u0001"', ['open']],
    ['quotes that end a raw string late', 'val a = """x""""', 'val a = "\u00010\u0001"', ['x']],
    ['a quote that is no character literal', "val a = 'ab", "val a = 'ab", []],
    [
      'braces inside and after a template',
      'val a = "${f { 1 }}" }',
      'val a = "\u00010\u0001" }',
      ['${f { 1 }}'],
    ],
  ])('masks %s', (_name, source, code, literals) => {
    expect(maskKotlinSource(source)).toEqual({ code, literals });
  });
});
