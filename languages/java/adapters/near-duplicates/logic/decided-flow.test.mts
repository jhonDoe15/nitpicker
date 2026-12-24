import { describe, expect, it } from 'vitest';
import { useRuleViews } from '../test-support/rule-views.mts';

const { decided } = useRuleViews();
const KOTLIN_FILE = 'src/main/kotlin/shop/Rules.kt';

function inClass(...lines: string[]): string {
  return ['import java.util.*; class Rules {', ...lines, '}'].join('\n');
}

function kotlin(...lines: string[]): string[] {
  return decided(lines.join('\n'), KOTLIN_FILE);
}

describe('decided-condition after library preconditions', () => {
  it('trusts statically imported Java checks, not one on a call result', () => {
    const text = [
      'import static com.google.common.base.Preconditions.checkState;',
      'import static java.util.Objects.requireNonNull;',
      'class Rules {',
      '  void f(int x, String s) {',
      '    checkState(x > 0);',
      '    requireNonNull(s);',
      '    requireNonNull(make());',
      '    requireNonNull();',
      '    if (x <= 0) { g(); }',
      '    if (s == null) { g(); }',
      '  }',
      '}',
    ].join('\n');

    expect(decided(text)).toEqual([
      '9: `x <= 0` is always false here: line 5 throws unless `x > 0`, so the code it guards never runs',
      '10: `s == null` is always false here: line 6 throws unless `s != null`, so the code it guards never runs',
    ]);
  });

  it('trusts Kotlin require, requireNotNull and an imported Spring assertion', () => {
    expect(
      kotlin(
        'import org.springframework.util.Assert.isTrue',
        'fun f(x: Int, y: Int, s: String?) {',
        '    require(x > 0)',
        '    requireNotNull(s)',
        '    isTrue(y > 0)',
        '    if (x <= 0) println(x)',
        '    if (s == null) println(x)',
        '    if (y <= 0) println(y)',
        '}',
      ),
    ).toEqual([
      '6: `x <= 0` is always false here: line 3 throws unless `x > 0`, so the code it guards never runs',
      '7: `s == null` is always false here: line 4 throws unless `s != null`, so the code it guards never runs',
      '8: `y <= 0` is always false here: line 5 throws unless `y > 0`, so the code it guards never runs',
    ]);
  });

  it('ignores a local function named like a precondition', () => {
    expect(
      kotlin(
        'fun require(b: Boolean) {}',
        'fun f(x: Int) {',
        '    require(x > 0)',
        '    if (x <= 0) println(x)',
        '}',
      ),
    ).toEqual([]);
  });

  it('keeps a test that repeats an assert, unless a require already proves it', () => {
    expect(
      kotlin(
        'fun f(x: Int) {',
        '    require(x > 0)',
        '    assert(x > 0)',
        '    if (x <= 0) println(x)',
        '}',
      ),
    ).toEqual([
      '4: `x <= 0` is always false here: line 2 throws unless `x > 0`, so the code it guards never runs',
    ]);
  });
});

describe('decided-condition on ranges, arms and models', () => {
  it('knows the bounds of Kotlin ranges', () => {
    expect(
      kotlin(
        'fun f(n: Int) {',
        '    for (i in 0..<n) {',
        '        if (i >= n) println(i)',
        '    }',
        '    for (j in n downTo 1) {',
        '        if (j < 1) println(j)',
        '    }',
        '}',
      ),
    ).toEqual([
      '3: `i >= n` is always false here: the loop on line 2 only runs for `i` in `0..<n`, so the code it guards never runs',
      '6: `j < 1` is always false here: the loop on line 5 only runs for `j` in `n downTo 1`, so the code it guards never runs',
    ]);
  });

  it('knows the absolute value of the fully qualified Kotlin abs only', () => {
    expect(
      kotlin(
        'fun f(d: Double): Int {',
        '    if (kotlin.math.abs(d) < 0) return 1',
        '    if (other.abs(d) < 0) return 2',
        '    return 0',
        '}',
      ),
    ).toEqual([
      '2: `kotlin.math.abs(d) < 0` is always false here: an absolute value is never negative, so the code it guards never runs',
    ]);
  });

  it('leaves a getter of a field on this to another object of the class', () => {
    const text = inClass(
      '  private int size;',
      '  public final int getSize() { return this.size; }',
      '  int f(Rules r) {',
      '    if (r.getSize() > 10) {',
      '      if (r.getSize() > 5) { return 1; }',
      '    }',
      '    return 0;',
      '  }',
    );

    expect(decided(text)).toEqual([
      '6: `r.getSize() > 5` is always true here: it is inside the `if (r.getSize() > 10)` on line 5',
    ]);
  });

  it('says a branch that returns or throws either way leaves', () => {
    const text = inClass(
      '  void f(int x) {',
      '    if (x > 1) {',
      '      if (x > 2) { return; } else { throw new IllegalStateException(); }',
      '    }',
      '    if (x > 1) { g(); }',
      '  }',
    );

    expect(decided(text)).toEqual([
      '6: `x > 1` is always false here: line 3 leaves when `x > 1` is true, so the code it guards never runs',
    ]);
  });
});

describe('decided-condition on branches that leave or fall together', () => {
  it('learns the condition that holds when only the else branch returns', () => {
    const text = inClass(
      '  void f(int x) {',
      '    if (x > 1) { g(); } else { return; }',
      '    if (x > 0) { g(); }',
      '  }',
    );

    expect(decided(text)).toEqual([
      '4: `x > 0` is always true here: line 3 returns when `x > 1` is false',
    ]);
  });

  it('excludes nothing in an arm that a case and the default share, nor in a do loop', () => {
    const text = inClass(
      '  void f(int c) {',
      '    switch (c) {',
      '      case 1: default: if (c == 1) { g(); }',
      '    }',
      '    do { c++; } while (c < 0);',
      '  }',
    );

    expect(decided(text)).toEqual([]);
  });

  it('reads Objects.equals only with two arguments', () => {
    const text = [
      'import java.util.Objects;',
      'class Rules {',
      '  void f(String s) {',
      '    if (Objects.equals(s) && Objects.equals(s, "a") && Objects.equals(s, "b")) { g(); }',
      '  }',
      '}',
    ].join('\n');

    expect(decided(text)).toEqual([
      '4: `Objects.equals(s, "b")` is always false here: `Objects.equals(s, "a")` comes first in the same `&&`',
    ]);
  });

  it.each([
    ['Integer', '1', '2'],
    ['Long', '1L', '2L'],
    ['Character', "'a'", "'b'"],
  ])('reads equals on %s against its own literals', (type, first, second) => {
    const test = `n.equals(${first}) && n.equals(${second})`;
    const text = inClass(`  void f(${type} n) {`, `    if (${test}) { g(); }`, '  }');

    expect(decided(text)).toEqual([
      `3: \`n.equals(${second})\` is always false here: \`n.equals(${first})\` comes first in the same \`&&\``,
    ]);
  });

  it.each([
    ['Long', '1', '2'],
    ['Character', '97', '98'],
    ['Integer', '1L', '2L'],
  ])('leaves equals on %s against another boxed type', (type, first, second) => {
    const test = `n.equals(${first}) && n.equals(${second})`;
    const text = inClass(`  void f(${type} n) {`, `    if (${test}) { g(); }`, '  }');

    expect(decided(text)).toEqual([]);
  });
});
