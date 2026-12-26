import { describe, expect, it } from 'vitest';
import { print } from './print.mts';
import { term } from './terms.mts';
import { and, binary, call, member, name, not, number, or } from './test-support/build.mts';
import type { Term } from './typed/term-types.mts';

const x = name('x');
const y = name('y');
const negative = (operand: Term): Term => term('unary', '-', [operand]);
const opaque = (text: string): Term => ({ ...term('opaque', text), loose: true });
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
    ['a word operator keeps its space', term('unary', 'typeof', [x]), 'typeof x'],
    ['a power groups its left power', binary('**', binary('**', x, y), y), '(x ** y) ** y'],
    ['a power keeps its right power', binary('**', x, binary('**', x, y)), 'x ** x ** y'],
    ['a disjunction in a conjunction', and(or(x, y), x), '(x || y) && x'],
    ['one operator twice', and(and(x, y), x), 'x && y && x'],
    ['nullish in a disjunction', or(term('logical', '??', [x, y]), x), '(x ?? y) || x'],
    ['a conjunction in nullish', term('logical', '??', [and(x, y), x]), '(x && y) ?? x'],
    ['a loose leaf as an operand', not(opaque('a = b')), '!(a = b)'],
    [
      'an assignment as an argument and as an operand',
      call(x, { ...opaque('a => b'), assignment: true }, opaque('a, b')),
      'x(a => b, (a, b))',
    ],
  ])('%s', (_case, node, expected) => {
    expect(print(node)).toBe(expected);
  });
});

describe('printing statements', () => {
  it.each([
    ['an empty block', block(), '{}'],
    ['an if without an else', term('if', undefined, [x, block()]), 'if (x) {}'],
    [
      'an if with an else',
      term('if', undefined, [x, block(term('return', undefined, [y])), block()]),
      'if (x) { return y; } else {}',
    ],
    [
      'an expression and a declaration',
      block(term('expression', undefined, [x]), term('declaration', 'let a;')),
      '{ x; let a; }',
    ],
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
