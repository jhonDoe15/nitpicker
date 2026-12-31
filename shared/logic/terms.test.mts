import { describe, expect, it } from 'vitest';
import { isBooleanValued, term } from './terms.mts';
import { and, binary, boolean, name, not, number, or } from './test-support/build.mts';
import type { Term } from './typed/term-types.mts';

const x = name('x');
const flag = boolean(name('flag'));
const compared = binary('<', x, number(1));
const conditional = (whenTrue: Term, whenFalse: Term): Term =>
  term('conditional', undefined, [x, whenTrue, whenFalse]);

describe('whether a term is always a boolean', () => {
  it.each([
    ['a chain of comparisons', and(compared, or(flag, compared)), true],
    ['a chain with a plain name', or(compared, x), false],
    ['a strict equality', binary('===', x, number(1)), true],
    ['a sum', binary('+', x, number(1)), false],
    ['an operation without an operator', term('binary', undefined, [x, x]), false],
    ['a negation', not(x), true],
    ['a negative number', term('unary', '-', [x]), false],
    ['a boolean literal', term('literal', 'true'), true],
    ['a name that reads like one', name('true'), false],
    ['a choice between booleans', conditional(flag, compared), true],
    ['a choice with a plain branch', conditional(flag, x), false],
  ])('answers for %s', (_case, node, expected) => {
    expect(isBooleanValued(node)).toBe(expected);
  });
});
