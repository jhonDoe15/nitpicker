import { describe, expect, it } from 'vitest';
import { decide } from '../decide.mts';
import { term } from '../terms.mts';
import { and, binary, boolean, integer, name, number, text } from '../test-support/build.mts';
import { variable } from '../test-support/typed.mts';
import { isIntegral } from './numbers.mts';
import type { Term } from '../typed/term-types.mts';

const x = integer(name('x'));
const flag = boolean(name('flag'));
const choice = (test: Term, whenTrue: Term, whenFalse: Term): Term =>
  term('conditional', undefined, [test, whenTrue, whenFalse]);
const negative = (operand: Term): Term => term('unary', '-', [operand]);

describe('which terms are whole numbers', () => {
  it('asks both branches of a conditional', () => {
    const node = choice(flag, x, x);
    const answer = (...integral: boolean[]) =>
      isIntegral(
        node,
        integral.map((value) => ({ integral: value })),
      );

    expect([
      answer(false, true, true),
      answer(false, true, false),
      answer(false, false, true),
    ]).toEqual([true, false, false]);
  });
});

describe('deciding whole-number arithmetic', () => {
  it.each([
    ['negation', [binary('>', x, number(0))], binary('<', negative(x), number(0))],
    ['subtraction', [], binary('===', binary('-', x, x), number(0))],
    ['multiplication', [binary('===', x, number(3))], binary('===', binary('*', x, x), number(9))],
    ['a conditional', [], binary('<=', choice(flag, number(1), number(2)), number(2))],
    ['a boolean conditional', [flag, x], choice(flag, x, number(0))],
    ['a boolean literal', [], term('literal', 'true')],
  ])('proves %s', async (_case, conditions, query) => {
    await expect(decide(conditions, query)).resolves.toBe('true');
  });

  it('knows nothing about the order of two strings', async () => {
    const early = binary('<', name('s'), text('a'));
    const late = binary('<', name('s'), text('b'));

    await expect(decide([early], late)).resolves.toBe('open');
    await expect(decide([and(early, late)], early)).resolves.toBe('true');
  });

  it('reads a fixed-width value as an integer when every number is one', async () => {
    const claim = binary('<=', variable('n'), number(2147483647));

    await expect(decide([], claim, { integers: true })).resolves.toBe('true');
  });
});
