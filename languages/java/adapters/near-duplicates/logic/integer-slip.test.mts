import { describe, expect, it } from 'vitest';
import { inClass, useRuleViews } from '../test-support/rule-views.mts';

const { slips } = useRuleViews();

describe('integer-slip on Java', () => {
  it('reports a difference compared with 0 and names the inputs', () => {
    const found = slips(inClass('  boolean after(int a, int b) {', '    return a - b > 0;', '  }'));

    expect(found.map((line) => line.replaceAll(/ = -?\d+/gu, ' = N'))).toEqual([
      '3: `a - b > 0` does not compare the operands: the subtraction overflows for a = N, b = N',
    ]);
  });

  it('reports a comparator that returns a difference', () => {
    const text = inClass(
      '  int compare(Item a, Item b) { return 0; }',
      '  int compareTo(int a, int b) {',
      '    return a - b;',
      '  }',
    );

    expect(slips(text).map((line) => line.replaceAll(/ = -?\d+/gu, ' = N'))).toEqual([
      '4: `a - b` is not a valid comparison result: the subtraction overflows for a = N, b = N',
    ]);
  });

  it('reports Math.abs used as an index or bucket', () => {
    const text = inClass(
      '  int bucket(int hash, int n) {',
      '    return Math.abs(hash) % n;',
      '  }',
      '  int pick(int[] items, int hash) {',
      '    return items[Math.abs(hash)];',
      '  }',
    );

    expect(slips(text)).toHaveLength(2);
  });

  it('does not report differences that cannot overflow', () => {
    const text = inClass(
      '  boolean a(int a, int b) {',
      '    if (a >= 0 && a < 1000 && b >= 0 && b < 1000) { return a - b > 0; }',
      '    return false;',
      '  }',
      '  boolean b(java.util.List<String> x, java.util.List<String> y) {',
      '    return x.size() - y.size() > 0;',
      '  }',
      '  boolean c(long a, long b) { return a < b; }',
      '  int d(int hash, int n) { return Math.floorMod(hash, n); }',
      '  int e(int hash, int n) {',
      '    if (hash != Integer.MIN_VALUE) { return Math.abs(hash) % n; }',
      '    return 0;',
      '  }',
    );

    expect(slips(text)).toEqual([]);
  });

  it('leaves a remainder test to SpotBugs on Java', () => {
    expect(slips(inClass('  boolean odd(int x) {', '    return x % 2 == 1;', '  }'))).toEqual([]);
  });
});

describe('integer-slip on Kotlin', () => {
  it('reports a difference and a remainder test on a parameter', () => {
    const text = [
      'class Rules {',
      '  fun after(a: Int, b: Int): Boolean { return a - b > 0 }',
      '  fun odd(x: Int): Boolean { return x % 2 == 1 }',
      '}',
    ].join('\n');

    expect(slips(text, 'src/main/kotlin/Rules.kt')).toHaveLength(2);
  });

  it('does not report a remainder test once the value is known to be non-negative', () => {
    const text = [
      'class Rules {',
      '  fun odd(x: Int): Boolean {',
      '    if (x < 0) { return false }',
      '    return x % 2 == 1',
      '  }',
      '}',
    ].join('\n');

    expect(slips(text, 'src/main/kotlin/Rules.kt')).toEqual([]);
  });
});

describe('integer-slip on JVM literals and conversions', () => {
  const NUMBERS = / = -?\d+/gu;
  const overflows = (expression: string): string =>
    `3: \`${expression}\` does not compare the operands: the subtraction overflows for a = N`;

  function returning(type: string, expression: string): string[] {
    const text = inClass(`  boolean f(${type}) {`, `    return ${expression};`, '  }');
    return slips(text).map((line) => line.replaceAll(NUMBERS, ' = N'));
  }

  it.each([
    'a - 0x7fffffff > 0',
    'a - 0b11 > 0',
    'a - 010 > 0',
    'a - 1_000 > 0',
    "a - 'a' > 0",
    "a - '\\u0041' > 0",
    "a - '\\n' > 0",
  ])('reads the constant in %s', (expression) => {
    expect(returning('int a', expression)).toEqual([overflows(expression)]);
  });

  it.each(['a - 5L > 0', 'a - Long.MAX_VALUE > 0'])('reads %s as a long', (expression) => {
    expect(returning('long a', expression)).toEqual([overflows(expression)]);
  });

  it('does not report a number too large for an int, or a fraction', () => {
    expect(returning('int a', 'a - 99999999999 > 0 && a - 1.5 > 0')).toEqual([]);
  });

  it('follows casts, Math.max and a comparison written with the 0 first', () => {
    const expressions = ['(int) a - b > 0', 'Math.max(a, b) - b > 0', '0 < a - b'];

    expect(expressions.map((expression) => returning('long a, int b', expression))).toEqual(
      expressions.map((expression) => [`${overflows(expression)}, b = N`]),
    );
  });

  it('follows a Kotlin conversion to a narrower type', () => {
    const text = 'fun f(a: Long, b: Int): Boolean = a.toInt() - b > 0';

    expect(
      slips(text, 'src/main/kotlin/Rules.kt').map((line) => line.replaceAll(NUMBERS, ' = N')),
    ).toEqual([
      '1: `a.toInt() - b > 0` does not compare the operands: the subtraction overflows for a = N, b = N',
    ]);
  });
});

describe('integer-slip on a callee without a name', () => {
  it('skips a remainder of its result', () => {
    const text = [
      'fun f(a: Int): Int {',
      '    if ((::foo)(a) % 2 == 1) { return 1 }',
      '    return 2',
      '}',
    ].join('\n');

    expect(slips(text, 'src/main/kotlin/shop/Rules.kt')).toEqual([]);
  });
});
