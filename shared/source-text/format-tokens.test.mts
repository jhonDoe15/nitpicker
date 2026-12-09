import { describe, expect, it } from 'vitest';
import {
  formatAgnosticText,
  formatAgnosticTokens,
  sourceLanguage,
  sourceLines,
} from './format-tokens.mts';
import { requireLanguage } from './source-languages.mts';
import { scanSource } from './scan-source.mts';
import { describeLines, movedLines } from './scope-moves.mts';
import type { DescribedLine, MovedContext, Token } from './typed/source-types.mts';

const NESTED = '/* a /* b */ c */ x';
const NEWLINE_TEXT = '\u0002n';

const lines = (...text: string[]): string => `${text.join('\n')}\n`;

function tokensOf(filePath: string, text: string): string[] {
  return formatAgnosticTokens(text, sourceLanguage(filePath)).map((token) => token.text);
}

describe('source text without what a formatter rewrites', () => {
  it.each([
    ['a.py', "print('hello ' + name)", 'print( "hello " + name )'],
    ['a.py', lines('if x == 1: print("v1")'), lines('if x == 1:', '    print("v1")')],
    ['a.py', lines('foo(a, b)'), lines('foo(', '    a,', '    b,', ')')],
    ['a.py', lines('x = [1, 2,]', 'd = {1: 2,}'), lines('x = [1, 2]', 'd = {1: 2}')],
    [
      'a.py',
      lines('def f():', '  if x:', '    return 1'),
      lines('def f():', '    if x:', '        return 1'),
    ],
    ['a.py', lines('x = 1;', 'a; b'), lines('x = 1', 'a', 'b')],
    ['a.py', lines('x = 1 #note'), lines('x = 1  # note')],
    ['a.py', lines("s = U'it\\'s'"), lines('s = "it\'s"')],
    ['a.py', lines('x = 1 + \\', '    2'), lines('x = 1 + 2')],
    ['a.ts', 'items.map(item => log(item,));', 'items.map((item) => log(item))'],
    ['a.ts', lines('a = b', "c = 'd'"), lines('a = b;', 'c = "d";')],
    ['a.ts', lines('a = b;', '(c)'), lines('a = b', ';(c)')],
    ['a.ts', ';;a', 'a'],
    ['a.ts', 'x = {;}', 'x = {}'],
    ['a.ts', lines('tag', '`a', 'b`'), lines('tag`a', 'b`')],
    ['a.kt', lines(NESTED), lines('/*  a /* b */ c */  x')],
    ['a.py', lines('x = f"{a}"'), lines("x = f'{a}'")],
    ['a.py', lines('if x:', '\tpass'), lines('if x:', '        pass')],
    ['a.py', lines('if x:', '    a', '\f    b'), lines('if x:', '    a', '    b')],
    ['a.py', lines('if lambda: 1: pass'), lines('if lambda: 1:', '    pass')],
    ['a.ts', lines('f(', '  a,', '  b,', ');'), lines('f(a, b)')],
    ['a.ts', lines('if (x)', '  foo()'), lines('if (x) foo();')],
    ['a.ts', lines('x = { a: 1, }; y = 1.50 + .5'), lines('x = {a:1}', 'y = 1.5 + 0.5')],
    ['a.ts', lines('function f() { return a }'), lines('function f() {', '  return a;', '}')],
    ['A.java', 'if(x==3){', 'if (x == 3) {'],
    ['A.java', lines('int[] a = {1, 2,};'), lines('int[] a = {1, 2};')],
    ['A.java', lines('/** One', ' * two three */'), lines('/**', ' * One two', ' * three', ' */')],
    ['A.kt', lines('listOf(a, b,);', 'val x = 1;'), lines('listOf(a, b)', 'val x = 1')],
    ['A.kt', lines('foo().bar() ?: baz'), lines('foo()', '    .bar()', '    ?: baz')],
    ['A.kt', lines('list.map { it + 1 }'), lines('list.map {', '    it + 1', '}')],
    ['a.go', 'if(x==3){', 'if x == 3 {'],
    ['a.go', lines('if (a > b) { return a }'), lines('if a > b {', '\treturn a', '}')],
    [
      'a.go',
      lines('for (i < n) {', '}', 'switch (v) {', '}'),
      lines('for i < n {', '}', 'switch v {', '}'),
    ],
    ['a.go', lines('x := 1; y := 2'), lines('x := 1', 'y := 2')],
    [
      'a.go',
      lines('f(a, b,)', 'x := []int{1, 2,}'),
      lines('f(a, b)', 'x := []int{', '\t1,', '\t2,', '}'),
    ],
    ['a.go', lines('n := 0X1F + 1E3'), lines('n := 0x1F + 1e3')],
    ['a.go', lines('x := 1 //note'), lines('x := 1 // note')],
  ])('reads %s the same before and after formatting', (filePath, before, after) => {
    expect(tokensOf(filePath, before)).toEqual(tokensOf(filePath, after));
  });

  it.each([
    [
      'a.py',
      lines('if flag:', '    flag = 0', '    print(1)'),
      lines('if flag:', '    flag = 0', 'print(1)'),
    ],
    ['a.py', lines('if x:', '    pass', 'print(x)'), lines('if x:', '    pass', '    print(x)')],
    ['a.py', 'print((value,))', 'print((value))'],
    ['a.py', 'a[1,]', 'a[1]'],
    ['a.py', String.raw`print(r"\'")`, `print(r"'")`],
    [
      'a.py',
      lines('def f():', '    return', '    print(1)'),
      lines('def f():', '    return print(1)'),
    ],
    ['a.py', lines('s = """a  b"""'), lines('s = """a b"""')],
    ['a.py', lines('s = "a  b"'), lines('s = "a b"')],
    ['a.ts', 'a + ++b', 'a++ + b'],
    ['a.ts', 'a - --b', 'a-- - b'],
    ['a.ts', 'if (x); f()', 'if (x) f()'],
    ['a.ts', lines('return x.y'), lines('return', 'x.y')],
    ['a.ts', lines('a', ';(function () {})()'), lines('a', '(function () {})()')],
    ['a.ts', `x = \`a  \${b}  c\``, `x = \`a \${b} c\``],
    ['a.ts', 'x = /a  b/', 'x = /a b/'],
    ['a.ts', 'x = [,]', 'x = []'],
    ['a.ts', 'x = [a,,]', 'x = [a,]'],
    ['a.ts', 'x = 010', 'x = 10'],
    ['a.ts', String.raw`x = String.raw` + '`\\n  a`', String.raw`x = String.raw` + '`\\n a`'],
    ['A.java', 'if (flag); value = 2;', 'if (flag) value = 2;'],
    ['A.java', 'a > 0 ? a + ++b : b', 'a > 0 ? a++ + b : b'],
    ['A.java', "char c = 'a';", 'char c = "a";'],
    [
      'A.java',
      lines('String s = """', '  a  b', '  """;'),
      lines('String s = """', '  a b', '  """;'),
    ],
    ['A.kt', lines('return', 'a'), lines('return a')],
    ['A.kt', lines('val x = a', '-1'), lines('val x = a - 1')],
    ['A.kt', lines('foo()', '{ x }'), lines('foo() { x }')],
    ['A.kt', `val s = """a  \${b}"""`, `val s = """a \${b}"""`],
    ['A.kt', '1.toString()', '1.tostring()'],
    ['a.go', lines('return', 'x'), lines('return x')],
    ['a.go', lines('x := a', '-1'), lines('x := a - 1')],
    ['a.go', 'if (a) || (b) {', 'if a || b {'],
    ['a.go', 's := "a  b"', 's := "a b"'],
    ['a.go', lines('s := `a', '  b`'), lines('s := `a', ' b`')],
    ['a.go', "r := 'a'", 'r := "a"'],
    ['a.go', 'f((a))', 'f(a)'],
  ])('tells a real edit of %s apart from formatting', (filePath, before, after) => {
    expect(tokensOf(filePath, before)).not.toEqual(tokensOf(filePath, after));
  });

  it('keeps the tokens of a multi-line string and of a comment on their own lines', () => {
    const described = sourceLines(
      lines('x = 1', 's = """a', '  b"""  # it\'s', 'y = 2'),
      sourceLanguage('a.py'),
    );

    expect(described?.map((line) => line?.tokens.length)).toEqual([undefined, 4, 3, 4, 4]);
  });

  it('reads the source of a branch line without what a formatter rewrites', () => {
    expect(formatAgnosticText("    if x == 1: print('v1')", 'a.py')).toBe(
      formatAgnosticText('if x == 1:', 'a.py'),
    );
    expect(formatAgnosticText('if (flag); value = 2;', 'A.java')).not.toBe(
      formatAgnosticText('if (flag) value = 2;', 'A.java'),
    );
    expect(formatAgnosticText('a  =  b', 'notes.txt')).toBe('a = b');
  });

  it('aligns only the source languages the presets analyze', () => {
    expect(
      ['a.pyi', 'a.mts', 'a.jsx', 'A.java', 'b.kts', 'e.go', 'c.vue', 'd.yaml'].map(
        (file) => sourceLanguage(file)?.name,
      ),
    ).toEqual(['python', 'javascript', 'javascript', 'java', 'kotlin', 'go', undefined, undefined]);
  });
});

describe('the scanner and the language registry', () => {
  it('splits a nested comment only for a language that nests them', () => {
    expect(tokensOf('a.kt', NESTED)).toEqual(tokensOf('a.kt', '/* a /* b */ c */x'));
    expect(tokensOf('a.kt', NESTED).at(-2)).toBe('x');
    expect(tokensOf('a.ts', NESTED).slice(-5, -1)).toEqual(['c', '*', '/', 'x']);
  });

  it('reads the braces of a formatted string as code', () => {
    expect(tokensOf('a.py', 'f"a{b}c{{d}}"')).toEqual(['\0sf"a{b}c{{d}}"', NEWLINE_TEXT]);
    expect(tokensOf('a.py', 'f"a{b["k"]}"')).toEqual(['\0sf"a{b["k"]}"', NEWLINE_TEXT]);
    expect(tokensOf('a.ts', '/a b/.test(x)')[0]).toBe('/a b/');
  });

  it('refuses a language whose string start has no matching kind', () => {
    const language = {
      ...requireLanguage(sourceLanguage('a.py')),
      strings: { start: /(?<opener>")/uy, kinds: {} },
    };

    expect(() => scanSource('"a"', language)).toThrow('Unknown string opener "');
  });

  it('refuses a value that is not one of the known languages', () => {
    expect(() => requireLanguage({ name: 'python' })).toThrow(
      'Expected a source language from sourceLanguage()',
    );
  });

  it('reads no lines of an oversized source and normalizes text of an unknown file', () => {
    expect(sourceLines('a'.repeat(1_000_001), sourceLanguage('a.py'))).toBeUndefined();
    expect(formatAgnosticText('  a \n b  ', undefined)).toBe('a b');
  });
});

describe('the scopes of described lines', () => {
  const word = (text: string, line: number): Token => ({ kind: 'word', text, line });

  it('ends a Python header at the end of the tokens when nothing closes it', () => {
    expect(describeLines([word('def', 1), word('f', 1)], { name: 'python' })).toEqual([
      undefined,
      { scope: 'def f', level: 0, tokens: ['def', 'f'], key: '0\0def\0f' },
    ]);
  });

  const described = (key: string, scope = 'scope'): DescribedLine => ({
    scope,
    level: 0,
    tokens: [key],
    key,
  });

  it('pairs a changed head line with the base line of the same text', () => {
    const context: MovedContext = {
      sides: {
        base: [undefined, described('x'), described('y')],
        head: [undefined, described('y')],
      },
      inBase: new Set([1, 2]),
      inHead: new Set([1]),
      anchorOf: () => -1,
    };

    expect([...movedLines(context)]).toEqual([[1, 2]]);
  });

  it('pairs nothing when two base anchors map to the same head line', () => {
    const base = [undefined, described('a'), described('a'), described('b')];
    const context: MovedContext = {
      sides: { base, head: [undefined, described('a'), described('b')] },
      inBase: new Set([3]),
      inHead: new Set([2]),
      anchorOf: () => 1,
    };

    expect([...movedLines(context)]).toEqual([]);
  });

  it('ignores a scope the head changes that the base never had', () => {
    const context: MovedContext = {
      sides: { base: [undefined, described('a', 'one')], head: [undefined, described('a', 'two')] },
      inBase: new Set([1]),
      inHead: new Set([1]),
      anchorOf: () => -1,
    };

    expect([...movedLines(context)]).toEqual([]);
  });
});

describe('the scopes of braced source', () => {
  it('names the scope of a line by the headers of its enclosing braces', () => {
    const described = sourceLines(
      'function f() {\n  if (x) { return 1; } // c\n}\n',
      sourceLanguage('a.ts'),
    );

    expect(
      described?.map((line) => line && [line.scope.replaceAll('\u0003', ' > '), line.level]),
    ).toEqual([
      undefined,
      ['function f ( )', 1],
      ['function f ( ) > if ( x )', 2],
      ['function f ( )', 1],
    ]);
  });
});
