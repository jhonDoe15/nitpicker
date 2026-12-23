import { describe, expect, it } from 'vitest';
import { inClass, useRuleViews } from './test-support/rule-views.mts';

const { branches } = useRuleViews();

describe('duplicate-branch on Java', () => {
  it('reports else-if arms that differ only in a renamed local, not ones that differ in a literal', () => {
    const text = inClass(
      '  int scale(int n, boolean wide, boolean tall) {',
      '    if (wide) {',
      '      int doubled = n * 2;',
      '      return doubled + 1;',
      '    } else if (tall) {',
      '      int twice = n * 2;',
      '      return twice + 1;',
      '    } else if (n > 9) {',
      '      int twice = n * 2;',
      '      return twice + 2;',
      '    }',
      '    return n;',
      '  }',
    );

    expect(branches(text)).toEqual([
      '6 enforceable: The arms for `wide` (line 3) and `tall` (line 6) have the same body. Merge them into one arm, or change the arm that was meant to differ.',
    ]);
  });

  it('reports switch cases with the same body, but not a case that falls through', () => {
    const text = inClass(
      '  String label(int code) {',
      '    switch (code) {',
      '      case 1:',
      '        audit(code);',
      '        return "low";',
      '      case 2:',
      '        audit(code);',
      '      case 4:',
      '        return "mid";',
      '      case 3:',
      '        audit(code);',
      '        return "low";',
      '      default:',
      '        return "high";',
      '    }',
      '  }',
      '  void audit(int code) {}',
    );

    expect(branches(text)).toEqual([
      '11 enforceable: The cases on lines 4 and 11 have the same body. Merge their labels into one case, or change the case that was meant to differ.',
    ]);
  });

  it.each(['default', 'case null, default', 'case null'])(
    'avoids a label merge with %s',
    (label) => {
      const text = inClass(
        '  int price(String size) {',
        '    return switch (size) {',
        '      case "XL" -> 40;',
        '      case "M" -> 20;',
        `      ${label} -> 20;`,
        ...(label === 'case null' ? ['      default -> 30;'] : []),
        '    };',
        '  }',
      );

      expect(branches(text)).toEqual([
        '6 enforceable: The cases on lines 5 and 6 have the same body. ' +
          'Check whether these cases should behave alike and change any that should differ.',
      ]);
    },
  );

  it('keeps an empty input guard ahead of the stream predicate it protects', () => {
    const text = inClass(
      '  int health(List<String> items) {',
      '    if (items.isEmpty()) { return 0; }',
      '    else if (items.stream().allMatch(this::ok)) { return 1; }',
      '    else { return 0; }',
      '  }',
    );

    expect(branches(text)).toEqual([]);
  });

  it('keeps a later condition behind its null guard', () => {
    const text = inClass(
      '  int score(boolean strict, String name) {',
      '    if (strict) { return 0; }',
      '    else if (name == null) { return 1; }',
      '    else if (name.isEmpty()) { return 0; }',
      '    return 2;',
      '  }',
    );

    expect(branches(text)).toEqual([]);
  });

  it('distinguishes the receivers of the same accessor', () => {
    const text = inClass(
      '  int score(String left, String right) {',
      '    if (left.isEmpty()) { return 0; }',
      '    else if (right.isEmpty()) { return 1; }',
      '    else { return 0; }',
      '  }',
    );

    expect(branches(text)).toEqual([
      '5 enforceable: The arms for `left.isEmpty()` (line 3) and `else` (line 5) have the same body. ' +
        'Keep the conditions in order and extract the shared behavior, or change the arm that should differ.',
    ]);
  });

  it('still compares arms across an independent condition', () => {
    const text = inClass(
      '  int score(boolean wide, boolean deep, boolean tall) {',
      '    if (wide) { return 1; }',
      '    else if (deep) { return 2; }',
      '    else if (tall) { return 1; }',
      '    return 0;',
      '  }',
    );

    expect(branches(text)).toEqual([
      '5 enforceable: The arms for `wide` (line 3) and `tall` (line 5) have the same body. ' +
        'Keep the conditions in order and extract the shared behavior, or change the arm that should differ.',
    ]);
  });

  it('still reports adjacent duplicates after a guard with the same body', () => {
    const text = inClass(
      '  int score(String name, boolean strict) {',
      '    if (name == null) { return 0; }',
      '    else if (name.isEmpty()) { return 2; }',
      '    else if (strict) { return 0; }',
      '    else { return 0; }',
      '  }',
    );

    expect(branches(text)).toEqual([
      '6 enforceable: The arms for `strict` (line 5) and `else` (line 6) have the same body. ' +
        'Merge them into one arm, or change the arm that was meant to differ.',
    ]);
  });

  it('leaves a two-arm if/else and a ternary to Error Prone DuplicateBranches', () => {
    const text = inClass(
      '  int same(int n, boolean flag) {',
      '    if (flag) { return n + 1; } else { return n + 1; }',
      '  }',
      '  int pick(int n, boolean flag) {',
      '    return flag ? n : n;',
      '  }',
    );

    expect(branches(text)).toEqual([]);
  });

  it('reports, as report-only, statements every arm starts or ends with when moving them is safe', () => {
    const text = inClass(
      '  void save(String name, boolean draft) {',
      '    if (draft) {',
      '      log(name);',
      '      store(name, 0);',
      '      flush();',
      '    } else {',
      '      log(name);',
      '      publish(name);',
      '      flush();',
      '    }',
      '  }',
      '  void count(int n, boolean draft) {',
      '    if (n > 0) {',
      '      n = n - 1;',
      '      int left = n;',
      '      store("a", left);',
      '    } else {',
      '      n = n - 1;',
      '      int left = n;',
      '      store("b", left);',
      '    }',
      '  }',
      '  void log(String name) {}',
      '  void store(String name, int n) {}',
      '  void publish(String name) {}',
      '  void flush() {}',
    );

    expect(branches(text)).toEqual([
      '3 descriptive: Every arm of the `if` on line 3 starts with the same statement. Move it before the `if`.',
      '3 descriptive: Every arm of the `if` on line 3 ends with the same statement. Move it after the `if`.',
    ]);
  });

  it('skips a case that an earlier case falls into and cases that match a type', () => {
    const text = inClass(
      '  int code(int n) {',
      '    switch (n) {',
      '      case 1:',
      '        audit(n);',
      '        break;',
      '      case 5:',
      '        flush();',
      '      case 2:',
      '        audit(n);',
      '        break;',
      '      default:',
      '        break;',
      '    }',
      '    return n;',
      '  }',
      '  double area(Shape o) {',
      '    return switch (o) {',
      '      case Circle c -> c.area();',
      '      case Square c -> c.area();',
      '      default -> 0.0;',
      '    };',
      '  }',
      '  void audit(int n) {}',
      '  void flush() {}',
    );

    expect(branches(text)).toEqual([]);
  });
});

describe('duplicate-branch on Kotlin', () => {
  it('reports equal when arms and an if/else whose two arms are the same', () => {
    const text = [
      'fun label(code: Int): String = when (code) {',
      '    1 -> "low"',
      '    2 -> "mid"',
      '    3 -> "low"',
      '    else -> "high"',
      '}',
      '',
      'fun sign(n: Int, strict: Boolean): Int {',
      '    if (strict) {',
      '        println(n)',
      '        return n * 2',
      '    } else {',
      '        println(n)',
      '        return n * 2',
      '    }',
      '}',
    ].join('\n');

    expect(branches(text, 'src/main/kotlin/shop/Rules.kt')).toEqual([
      '4 enforceable: The cases on lines 2 and 4 have the same body. Merge their labels into one case, or change the case that was meant to differ.',
      '12 enforceable: The arms for `strict` (line 9) and `else` (line 12) have the same body. Merge them into one arm, or change the arm that was meant to differ.',
    ]);
  });

  it('keeps arms apart when a lambda local hides the outer variable or a type test picks the arm', () => {
    const text = [
      'fun shadow(a: Boolean, x: Int, y: Int) {',
      '    if (a) {',
      '        println(x)',
      '        run { val x = 1; println(x) }',
      '    } else if (y > 1) {',
      '        println(y)',
      '        run { val y = 1; println(y) }',
      '    } else {',
      '        println(0)',
      '    }',
      '}',
      '',
      'fun area(o: Any): Double {',
      '    if (o is Circle) {',
      '        return o.area()',
      '    } else if (o is Square) {',
      '        return o.area()',
      '    }',
      '    return when (o) {',
      '        is Circle -> o.area()',
      '        is Square -> o.area()',
      '        else -> 0.0',
      '    }',
      '}',
    ].join('\n');

    expect(branches(text, 'src/main/kotlin/shop/Rules.kt')).toEqual([]);
  });
});

describe('duplicate-branch on Kotlin', () => {
  const file = 'src/main/kotlin/shop/Rules.kt';

  it('does not suggest a label merge with else', () => {
    const text = [
      'class Rules {',
      '  fun label(code: Int): String {',
      '    return when (code) {',
      '      1 -> { audit(code); audit(code + 1); "low" }',
      '      2 -> "mid"',
      '      else -> { audit(code); audit(code + 1); "low" }',
      '    }',
      '  }',
      '  fun audit(code: Int) {}',
      '}',
    ].join('\n');

    expect(branches(text, file).join()).toContain('Check whether these cases should behave alike');
    expect(branches(text, file).join()).not.toContain('Merge their labels');
  });

  it('respects a guard between equal arms', () => {
    const text = [
      'class Rules {',
      '  fun price(order: Order): Int {',
      '    if (order.total > 100) { audit(order); audit(order); return 1 }',
      '    else if (order.total > 50) { return 2 }',
      '    else if (order.total > 10) { audit(order); audit(order); return 1 }',
      '    return 0',
      '  }',
      '}',
    ].join('\n');

    expect(branches(text, file)).toEqual([]);
  });
});
