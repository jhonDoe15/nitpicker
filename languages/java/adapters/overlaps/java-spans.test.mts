import { describe, expect, it } from 'vitest';
import { javaSpans, lineLocator } from './java-spans.mts';

const SOURCE = [
  'package demo;',
  '',
  '/** A class { with braces in its Javadoc. */',
  'public class Outer {',
  '  private final Map<String, List<Integer>> counts = new HashMap<>();',
  '  private final Runnable job = () -> {',
  '    run("}");',
  '  };',
  '',
  '  @Override',
  '  public String toString() {',
  "    char brace = '{';",
  '    String block = """',
  '        }',
  '        """;',
  '    return new Object() {',
  '      int x() { return 1; }',
  '    }.toString() + brace + block;',
  '  }',
  '',
  '  static class Inner<T> {',
  '    T value; // }',
  '    Inner(T value) {',
  '      this.value = value;',
  '    }',
  '  }',
  '}',
].join('\n');

describe('javaSpans', () => {
  it('finds classes and members, skipping braces in comments, strings, characters and text blocks', () => {
    expect(javaSpans(SOURCE)).toStrictEqual([
      { kind: 'javadoc', start: 3, end: 3 },
      { kind: 'member', name: 'Outer#job@6', start: 6, end: 8 },
      { kind: 'member', name: 'Outer#toString@10', start: 10, end: 19 },
      { kind: 'member', name: 'Outer$Inner#Inner@23', start: 23, end: 25 },
      { kind: 'class', name: 'Outer$Inner', start: 21, end: 26 },
      { kind: 'class', name: 'Outer', start: 4, end: 27 },
    ]);
  });

  it('spans a Javadoc comment over all its lines, and not an empty block comment', () => {
    expect(
      javaSpans(['/**/', '/**', ' * @author x', ' */', 'class A {}'].join('\n')),
    ).toStrictEqual([
      { kind: 'javadoc', start: 2, end: 4 },
      { kind: 'class', name: 'A', start: 5, end: 5 },
    ]);
  });
});

describe('lineLocator', () => {
  it('names the class, member, Javadoc comment and declared field at a line', () => {
    const at = lineLocator(SOURCE);

    expect([3, 5, 7, 17, 22].map((line) => at(line))).toStrictEqual([
      {
        className: undefined,
        member: undefined,
        javadoc: 3,
        field: undefined,
        catchLine: undefined,
      },
      {
        className: 'Outer',
        member: undefined,
        javadoc: undefined,
        field: 'counts',
        catchLine: undefined,
      },
      {
        className: 'Outer',
        member: 'Outer#job@6',
        javadoc: undefined,
        field: undefined,
        catchLine: undefined,
      },
      {
        className: 'Outer',
        member: 'Outer#toString@10',
        javadoc: undefined,
        field: undefined,
        catchLine: undefined,
      },
      {
        className: 'Outer$Inner',
        member: undefined,
        javadoc: undefined,
        field: 'value',
        catchLine: undefined,
      },
    ]);
  });

  it('names the catch clause a line is in, from its catch keyword, however the clause is laid out', () => {
    const at = lineLocator(
      [
        'class A {',
        '  void m() {',
        '    try {',
        '      run();',
        '    }',
        '    catch (IllegalStateException // two lines',
        '        e) {',
        '      log();',
        '    } catch (RuntimeException e) { }',
        '  }',
        '}',
      ].join('\n'),
    );

    expect([4, 6, 7, 8, 9].map((line) => at(line).catchLine)).toStrictEqual([
      undefined,
      6,
      6,
      6,
      9,
    ]);
  });
});

describe('javaSpans of members that call something', () => {
  it('names a field whose value is a call by the field, and a block without a name', () => {
    const source = [
      'class A {',
      '  Runnable job = make(() -> {',
      '  });',
      '  static {',
      '  }',
      '}',
    ].join('\n');

    expect(javaSpans(source)).toStrictEqual([
      { kind: 'member', name: 'A#job@2', start: 2, end: 3 },
      { kind: 'member', name: 'A#<init>@4', start: 4, end: 5 },
      { kind: 'class', name: 'A', start: 1, end: 6 },
    ]);
  });
});
