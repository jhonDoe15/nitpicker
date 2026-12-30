import { describe, expect, it } from 'vitest';
import { namesOf } from '../../test-support/check-runner.mts';
import { valueCheckMessage } from '../value-checks.mts';
import { NEGATIVE_COUNT_RULE } from '../../../../catalog/rules/review-rule-names.mts';

const names = namesOf(NEGATIVE_COUNT_RULE);

function message(kotlin: boolean) {
  const row = {
    rule: NEGATIVE_COUNT_RULE,
    file: 'A.java',
    line: 1,
    data: { name: 'repeat', text: 'a - b' },
  };
  return valueCheckMessage({ ...row, kotlin });
}

describe('NegativeCountArgument in Java', () => {
  it('reports repeat and constructors given a subtraction', () => {
    expect(
      names(
        [
          'String pad(String text, int width) { return " ".repeat(width - text.length()) + text; }',
          'List<String> make(List<String> a, List<String> b) { return new ArrayList<>(a.size() - b.size()); }',
          'int[] cut(int[] a, int n) { return Arrays.copyOf(a, a.length - n); }',
        ].join('\n'),
      ),
    ).toEqual(['repeat', 'ArrayList', 'copyOf']);
  });

  it('reports a count kept in a local', () => {
    expect(
      names(
        'String pad(String text, int width) { int gap = width - text.length(); return " ".repeat(gap); }',
      ),
    ).toEqual(['repeat']);
  });

  it('leaves clamped, guarded and constant counts', () => {
    expect(
      names(
        [
          'String a(String t, int w) { return " ".repeat(Math.max(0, w - t.length())); }',
          'String b(String t, int w) { if (w > t.length()) { return " ".repeat(w - t.length()); } return t; }',
          'String c(String t, int w) { int gap = w - t.length(); if (gap <= 0) { return t; } return " ".repeat(gap); }',
          'String d(int w) { return " ".repeat(w - 1); }',
          'String e(int w) { return " ".repeat(w); }',
          'String f(String t, int w) { return t.length() >= w ? t : " ".repeat(w - t.length()); }',
          'String g(String t, int maxLen) { return " ".repeat(maxLen - t.length()); }',
          'int[] h(Object p, int[] a) { int n = 0; if (p != null) { n++; } return Arrays.copyOf(a, a.length - n); }',
        ].join('\n'),
      ),
    ).toEqual([]);
  });
});

describe('NegativeCountArgument in Kotlin', () => {
  it('reports takeLast and drop with a subtraction', () => {
    expect(
      names(
        [
          'fun merge(a: List<Int>, b: List<Int>) = a + b.takeLast(b.size - a.size)',
          'fun rest(a: List<Int>, n: Int) = a.drop(a.size - n)',
        ].join('\n'),
        { kotlin: true },
      ),
    ).toEqual(['takeLast', 'drop']);
  });

  it('leaves coerceAtLeast and the top-level repeat', () => {
    expect(
      names(
        [
          'fun merge(a: List<Int>, b: List<Int>) = a + b.takeLast((b.size - a.size).coerceAtLeast(0))',
          'fun loop(n: Int, m: Int) { repeat(n - m) { println(it) } }',
          'fun pad(t: String, w: Int) = " ".repeat(maxOf(0, w - t.length))',
        ].join('\n'),
        { kotlin: true },
      ),
    ).toEqual([]);
  });
});

describe('NegativeCountArgument sinks, guards and message', () => {
  it('reports a list built with a subtraction as its size', () => {
    expect(
      names('fun rest(n: Int, used: Int) { val rows = List(n - used) { 0 } }', { kotlin: true }),
    ).toEqual(['List']);
    expect(names('void a(int n, int m) { Object[] rows = new ArrayList(n - m); }')).toEqual([
      'ArrayList',
    ]);
  });

  it('takes a comparison in an unbraced if on the same statement as a guard', () => {
    expect(
      names('String pad(int n, int used) { if (n > used) return " ".repeat(n - used); }'),
    ).toEqual([]);
  });

  it('leaves a local that does not hold a subtraction', () => {
    expect(names('String pad(int width) { int gap = width; return " ".repeat(gap); }')).toEqual([]);
  });

  it('names the exceptions and the clamp of the language', () => {
    expect(message(false)).toBe(
      '`repeat(a - b)` throws `IllegalArgumentException` or `NegativeArraySizeException` ' +
        'when the right side is larger, because the count is negative; `Math.max(0, ...)` the ' +
        'count, or check the relation of the two sides first.',
    );
    expect(message(true)).toBe(
      '`repeat(a - b)` throws `IllegalArgumentException` when the right side is larger, ' +
        'because the count is negative; `coerceAtLeast(0)` the count, or check the relation of ' +
        'the two sides first.',
    );
  });
});
