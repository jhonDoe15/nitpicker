import { describe, expect, it } from 'vitest';
import type { Token } from '../../../reuse/jvm-reuse-types.mts';
import {
  constantNames,
  enumValueNames,
  isClassNameTokens,
  isConstantTokens,
  literalNames,
} from './safe-values.mts';

const PIECE = /"[^"]*"|[A-Za-z_$][\w$]*|\d+|->|\+=|[^\s]/gu;

function tokens(text: string): Token[] {
  return text.split('\n').flatMap((line, index) =>
    [...line.matchAll(PIECE)].map(([piece]): Token => {
      const kind = /^"/u.test(piece)
        ? 'string'
        : /^\d/u.test(piece)
          ? 'number'
          : /^[A-Za-z_$]/u.test(piece)
            ? 'identifier'
            : 'punctuation';
      return { text: piece, kind, line: index + 1 };
    }),
  );
}

function source(text: string, kotlin = false) {
  return { tokens: tokens(text), kotlin };
}

describe('isConstantTokens and isClassNameTokens', () => {
  it('accepts a dotted constant and rejects a single name or a call', () => {
    expect(isConstantTokens(tokens('Limits . MAX_SIZE'))).toBe(true);
    expect(isConstantTokens(tokens('MAX_SIZE'))).toBe(false);
    expect(isConstantTokens(tokens('Limits . max'))).toBe(false);
    expect(isConstantTokens(tokens('Limits MAX_SIZE'))).toBe(false);
  });

  it('accepts a class name call in Java and a class reference in Kotlin', () => {
    expect(isClassNameTokens(tokens('Page . class . getSimpleName ( )'))).toBe(true);
    expect(isClassNameTokens(tokens('Page::class.simpleName'))).toBe(true);
    expect(isClassNameTokens(tokens('Page . name'))).toBe(false);
  });
});

describe('constantNames', () => {
  it.each([
    ['a Java constant', 'String LIMIT = x ;', false, ['LIMIT']],
    [
      'a Java parameter named like a constant',
      'void f ( String LIMIT , int n ) { g ( LIMIT ) ; }',
      false,
      [],
    ],
    ['a Java parameter before a lambda arrow', 'run ( LIMIT -> g ( LIMIT ) ) ;', false, ['LIMIT']],
    ['a Kotlin parameter', 'fun f ( LIMIT : String , OTHER : Int )', true, []],
    ['a Kotlin constant', 'val LIMIT : String = x', true, ['LIMIT']],
    ['a Kotlin name after a comma', 'f ( a , LIMIT : String )', true, []],
    ['a Java name after a keyword', 'return LIMIT ;', false, ['LIMIT']],
  ])('reads %s', (_name, text, kotlin, expected) => {
    expect([...constantNames(source(text, kotlin))]).toEqual(expected);
  });

  it('reads the names a string template uses', () => {
    const template: Token = { text: '"$LIMIT"', kind: 'string', line: 1, names: ['LIMIT', 'name'] };
    const plain: Token = { text: '"x"', kind: 'string', line: 1 };

    expect([...constantNames({ tokens: [template, plain], kotlin: true })]).toEqual(['LIMIT']);
  });
});

describe('literalNames', () => {
  it.each([
    ['a name assigned only text', 'String a = "x" ;', false, ['a']],
    ['a name also assigned a call', 'String a = "x" ;\na = f ( ) ;', false, []],
    ['a name appended to', 'String a = "x" ;\na += "y" ;', false, []],
    ['a member assigned text', 'this . a = "x" ;', false, ['a']],
    ['a member of another object', 'o . a = f ( ) ;', false, []],
    ['a name declared without a value', 'void f ( String a ) { }', false, []],
    ['a name used as a lambda parameter', 'x -> g ( x )', false, []],
    ['a name assigned a text with a template', 'String a = "x" ;', true, ['a']],
    ['a Kotlin val with a text', 'val a = "x"', true, ['a']],
    ['a Kotlin val with a type and a text', 'val a : String = "x"', true, ['a', 'String']],
    ['a Kotlin val with a type and a call', 'val a : String = f ( )', true, []],
    ['a Kotlin val without a value', 'val a : String\nf ( a )', true, []],
    ['a Kotlin text followed by a call', 'val a = "x" + b', true, []],
    ['a Kotlin text ending the line', 'val a = "x"\nf ( )', true, ['a']],
    ['a Java text not ending the statement', 'String a = "x" + b ;', false, []],
    ['a Java generic and array declaration', 'List < String > a ;\nString [ ] b ;', false, []],
    ['a Java text at the end of the file', 'String a = "x"', false, []],
    ['a Kotlin assignment at the start of the file', 'a = "x"', true, ['a']],
    ['a Kotlin loop variable', 'for ( a in b )', true, []],
  ])('reads %s', (_name, text, kotlin, expected) => {
    expect([...literalNames(source(text, kotlin))]).toEqual(expected);
  });

  it('does not read a text with a template as literal', () => {
    const template: Token = { text: '"$b"', kind: 'string', line: 1, names: ['b'] };
    const list = [...tokens('val a ='), template];

    expect([...literalNames({ tokens: list, kotlin: true })]).toEqual([]);
  });
});

describe('enumValueNames', () => {
  it.each([
    ['a Java enum parameter', 'enum Color { RED }\nvoid f ( Color c ) { }', false, ['c']],
    [
      'a name that is also another type',
      'enum Color { RED }\nvoid f ( Color c , Size c ) { }',
      false,
      [],
    ],
    ['a Kotlin enum parameter', 'enum class Color { RED }\nfun f ( c : Color )', true, ['c']],
    [
      'an enum with its own toString',
      'enum Color { RED }\nString toString ( ) { }\nvoid f ( Color c ) { }',
      false,
      [],
    ],
    ['a name declared without an enum', 'void f ( String c ) { }', false, []],
    ['a Kotlin name without a type', 'fun f ( c )', true, []],
    ['a Kotlin enum at the end of the file', 'enum Color', true, []],
    [
      'a toString at the start of the file',
      'toString ( ) { }\nenum Color { }\nvoid f ( Color c ) { }',
      false,
      ['c'],
    ],
    ['an enum without a name', 'enum { }\nvoid f ( Color c ) { }', false, []],
  ])('reads %s', (_name, text, kotlin, expected) => {
    expect([...enumValueNames(source(text, kotlin))]).toEqual(expected);
  });
});
