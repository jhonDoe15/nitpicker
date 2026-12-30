import { describe, expect, it } from 'vitest';
import { normalizeSource } from './normalize.mts';

const OPEN = String.fromCodePoint(36, 123);
const squash = (text: string): string => text.replace(/\s+/gu, '');

function normalize(text: string, syntax: string): string {
  return normalizeSource({ text, syntax });
}

function lineCount(text: string): number {
  return text.split('\n').length;
}

describe('Python sources', () => {
  const source = [
    'import os',
    'from app import (first,',
    '    second)',
    '__all__ = ["first"]',
    'ROWS = [("a", 1), ("b", 2)]',
    '@cached(60)',
    'def total(items, rate=1.5e3):  # sum it',
    '    """Docstring # not a comment',
    '    over lines."""',
    '    value = {"k": 1}',
    '    for item in items:',
    '        if item.price > 0 and f"{item.name}" == r"x#y":',
    '            value[item.key] = item.price * rate',
    '    return value',
    '',
  ].join('\n');

  it('renames names, strings and numbers, and drops comments, imports and data', () => {
    expect(squash(normalize(source, 'python'))).toBe(
      squash(
        '_ = 0 @_(0) def _(_, _=0): "" _ = 0 for _ in _: if _._ > 0 and "" == "": ' +
          '_[_._] = _._ * _ return _',
      ),
    );
  });

  it('keeps every line break, so findings map back to the original lines', () => {
    expect(lineCount(normalize(source, 'python'))).toBe(lineCount(source));
  });

  it('treats a bracket after a name as a call or a subscript, not as a data literal', () => {
    expect(squash(normalize('run([1, 2])\nvalue[0] = (1, 2)\n', 'python'))).toBe(
      squash('_ (0) _ [0] = 0'),
    );
  });

  it('keeps a literal list that holds a name', () => {
    expect(squash(normalize('names = [first, 1]\n', 'python'))).toBe(squash('_ = [_ , 0]'));
  });

  it('treats a dict of qualified enum names as data, and keeps a call on a qualified name', () => {
    const text = 'NAMES = {\n    Status.NEW: "new",\n    Status.OLD: "old",\n}\nrun(Status.NEW)\n';

    expect(squash(normalize(text, 'python'))).toBe(squash('_ = 0 _(_._)'));
  });
});

describe('Kotlin sources', () => {
  const source = [
    'package demo.app',
    'import demo.other.*',
    '/* block /* nested */ still comment */',
    'class Cart(private val items: List<Item>) {',
    '    fun label(name: String): String {',
    '        val table = mapOf("a" to 1, "b" to 2)',
    '        val text = """raw $name',
    '        text"""',
    '        return "x ' + OPEN + 'items.map { "q" }} $name" + \'c\' + `weird name`',
    '    }',
    '}',
    '',
  ].join('\n');

  it('renames names, strings, templates and numbers, and drops comments and imports', () => {
    expect(squash(normalize(source, 'kotlin'))).toBe(
      squash(
        'class _(_ val _: _<_>) { fun _(_: _): _ { val _ = _ 0 val _ = "" return "" + "" + _ } }',
      ),
    );
  });

  it('keeps every line break', () => {
    expect(lineCount(normalize(source, 'kotlin'))).toBe(lineCount(source));
  });

  it('keeps a call that holds a name', () => {
    expect(squash(normalize('val x = listOf(first, 2)\n', 'kotlin'))).toBe(
      squash('val _ = _(_, 0)'),
    );
  });

  it('treats a when table of qualified names and a map of them as data, and keeps logic', () => {
    const text = [
      'fun name(c: Color) = when (c) {',
      '    Color.RED -> "red"',
      '    Color.BLUE -> "blue"',
      '}',
      'val table = mapOf(Color.RED to 1)',
      'fun pick(c: Int) = when (c) {',
      '    1 -> run(c)',
      '    else -> 0',
      '}',
      '',
    ].join('\n');

    expect(squash(normalize(text, 'kotlin'))).toBe(
      squash('fun _(_: _) = when (_) 0 val _ = _ 0 fun _(_: _) = when (_) { 0 -> _(_) else -> 0 }'),
    );
  });
});

describe('Java sources', () => {
  const source = [
    'package demo.app;',
    'import java.util.List;',
    '/* block */',
    'class Cart {',
    '    private static final int[] SIZES = {1, 2};',
    '    String label(List<Item> items, char mark) {',
    '        var names = List.of("a", "b");',
    '        String text = """',
    '            raw "quoted" text',
    '            """;',
    "        return items.get(0).name + mark + 'c' + 1.5f; // tail",
    '    }',
    '}',
    '',
  ].join('\n');

  it('renames names, strings, characters and numbers, and drops comments, imports and data', () => {
    expect(squash(normalize(source, 'java'))).toBe(
      squash(
        'class _ { private static final int[] _ = 0; _ _(_<_> _, char _) { var _ = _._ 0; ' +
          '_ _ = ""; return _._(0)._ + _ + "" + 0; } }',
      ),
    );
  });

  it('keeps every line break', () => {
    expect(lineCount(normalize(source, 'java'))).toBe(lineCount(source));
  });
});

describe('Go sources', () => {
  const source = [
    'package shop',
    'import (',
    '\t"fmt"',
    '\tlog "example.com/log"',
    ')',
    'var sizes = []int{1, 2}',
    'func Label(items []Item, mark rune) (string, error) {',
    '\ttext := `raw "quoted"',
    '\t\ttext`',
    '\tif items == nil {',
    "\t\treturn fmt.Sprint(mark, 'c', 1.5), nil // tail",
    '\t}',
    '\treturn text, nil',
    '}',
    '',
  ].join('\n');

  it('renames names, strings, runes and numbers, and drops comments, imports and data', () => {
    expect(squash(normalize(source, 'go'))).toBe(
      squash(
        'var _ = []int0 func _(_ []_, _ rune) (string, error) { _ := "" if _ == nil { ' +
          'return _._(_, "", 0), nil } return _, nil }',
      ),
    );
  });

  it('keeps every line break', () => {
    expect(lineCount(normalize(source, 'go'))).toBe(lineCount(source));
  });
});

describe('an unknown syntax', () => {
  it('is refused', () => {
    expect(() => normalize('', 'ruby')).toThrow('Unknown syntax ruby');
  });
});

describe('brackets at the edges of a source', () => {
  it.each([
    ['python', '[1, 2]\n', '0'],
    ['kotlin', '(1)\n', '(0)'],
    ['java', '(1);\n', '(0);'],
    ['java', '{1, 2}\n', '{0,0}'],
    ['java', 'a) + 1;\n', '_)+0;'],
  ])('normalizes a %s file holding %j', (syntax, text, expected) => {
    expect(squash(normalize(text, syntax))).toBe(expected);
  });
});
