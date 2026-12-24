import { describe, expect, it } from 'vitest';
import { inClass, useRuleViews } from '../../test-support/rule-views.mts';

const { decided } = useRuleViews();
const ALWAYS_TRUE =
  '2: `b.n == 1` is always true here: it is in the true branch of the conditional `b.n == 1` on line 2';

function inBranch(value: string): string[] {
  return decided(inClass(`  Object f(Box b, boolean y) { return b.n == 1 ? ${value} : null; }`));
}

describe('decided-condition after effects earlier in the branch of a conditional', () => {
  it.each([
    ['an earlier operand', 'reset() && b.n == 1'],
    ['an earlier operand of a negated chain', '!(reset() || b.n == 1)'],
    ['an earlier operand of an inner chain', 'y && (reset() || b.n == 1)'],
    ['an earlier argument', 'show(reset(), b.n == 1 || y)'],
    ['an earlier assignment', 'show(b.n = 2, b.n == 1 ? 1 : 2)'],
    ['the test of an inner conditional', '(reset() ? (b.n == 1 ? 1 : 2) : 3)'],
  ])('forgets the test after %s', (_name, value) => {
    expect(inBranch(value)).toEqual([]);
  });

  it.each([
    ['nothing', 'show(b.n == 1 && y)'],
    ['a later operand', 'b.n == 1 && reset()'],
    ['a later argument', 'show(b.n == 1 && y, reset())'],
    ['a lambda', 'show(() -> reset(), b.n == 1 && y)'],
    ['a method reference', 'show(Rules::reset, b.n == 1 && y)'],
    ['an array of a known size', 'show(new int[] {1}, b.n == 1 && y)'],
    ['the other branch', '(b.m == 2 ? reset() : b.n == 1 && y)'],
  ])('keeps the test beside %s', (_name, value) => {
    expect(inBranch(value)).toEqual([ALWAYS_TRUE]);
  });

  it('forgets the test after an earlier arm of a Kotlin when', () => {
    const when = (first: string) =>
      decided(
        `fun f(b: Box, y: Boolean): Int = if (b.n == 1) when { ${first} -> 1; b.n == 1 -> 2; else -> 3 } else 4`,
        'src/main/kotlin/shop/Rules.kt',
      );

    expect(when('reset()')).toEqual([]);
    expect(when('y')).toEqual([
      '1: `b.n == 1` is always true here: it is in the true branch of the conditional `b.n == 1` on line 1',
    ]);
  });
});
