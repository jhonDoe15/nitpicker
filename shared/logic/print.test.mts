import { describe, expect, it } from 'vitest';
import { print } from './print.mts';
import { term } from './terms.mts';
import { binary, call, member, name, not, number } from './test-support/build.mts';
import type { Term } from './typed/term-types.mts';

const x = name('x');
const y = name('y');
const negative = (operand: Term): Term => term('unary', '-', [operand]);
const block = (...statements: Term[]): Term => term('block', undefined, statements);

describe('printing expressions', () => {
  it.each([
    ['a doubled sign stays two operators', negative(negative(x)), '-(-x)'],
    [
      'a conditional inside a conditional test is grouped',
      term('conditional', undefined, [term('conditional', undefined, [x, y, x]), x, y]),
      '(x ? y : x) ? x : y',
    ],
    ['floor division binds loosest', binary('*', binary('//', x, y), y), '(x // y) * y'],
    ['an index keeps its key bare', term('index', undefined, [x, binary('+', y, y)]), 'x[y + y]'],
    ['a method on this', call(member(term('this'), 'run'), x), 'this.run(x)'],
    ['an integer receiver is grouped', member(number(1), 'toString'), '(1).toString'],
    ['an opaque leaf that is not loose needs no group', not(term('opaque', 'await x')), '!await x'],
  ])('%s', (_case, node, expected) => {
    expect(print(node)).toBe(expected);
  });
});

describe('printing statements', () => {
  it.each([
    ['an empty block', block(), '{}'],
    ['a bare return and throw', block(term('return'), term('throw')), '{ return; throw; }'],
    [
      'jumps with and without a label',
      block(term('break'), term('continue', 'outer'), term('break', 'outer'), term('continue')),
      '{ break; continue outer; break outer; continue; }',
    ],
  ])('%s', (_case, node, expected) => {
    expect(print(node)).toBe(expected);
  });
});
