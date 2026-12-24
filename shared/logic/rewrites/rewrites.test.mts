import { describe, expect, it } from 'vitest';
import { normalize } from '../normalize.mts';
import { print } from '../print.mts';
import { simplerForms } from '../simplify/simpler-forms.mts';
import { term, withRange } from '../terms.mts';
import { exactFixText } from '../fixes/exact-fix.mts';
import { and, binary, name, not, or } from '../test-support/build.mts';
import type { Term } from '../typed/term-types.mts';

const x = name('x');
const y = name('y');
const literal = (value: string): Term => term('literal', value);
const block = (...statements: Term[]): Term => term('block', undefined, statements);
const returns = (value: Term): Term => term('return', undefined, [value]);
const when = (test: Term, ...branches: Term[]): Term => term('if', undefined, [test, ...branches]);
const call = (callee: string): Term => term('expression', undefined, [name(callee)]);

function normalized(node: Term): string {
  return print(normalize(node, { booleanContext: true }).term);
}

describe('normalizing a condition', () => {
  it.each([
    ['negated true', not(literal('true')), 'false'],
    ['negated false', not(literal('false')), 'true'],
    ['an absorbing left operand', and(literal('false'), x), 'false'],
    ['a neutral left operand', and(literal('true'), x), 'x'],
    ['an absorbing left disjunct', or(literal('true'), x), 'true'],
    [
      'a ternary that answers true first',
      term('conditional', undefined, [x, literal('true'), y]),
      'x || y',
    ],
    ['a neutral right operand', and(x, literal('true')), 'x'],
    ['an absorbing right operand that cannot be skipped', and(x, literal('false')), 'false'],
    [
      'a ternary that answers false first',
      term('conditional', undefined, [x, literal('false'), y]),
      '!x && y',
    ],
    [
      'a ternary that answers false then true',
      term('conditional', undefined, [x, literal('false'), literal('true')]),
      '!x',
    ],
    [
      'a right operand that must still be evaluated',
      and(binary('/', x, y), literal('false')),
      'x / y && false',
    ],
    ['repeated operands in any order', and(and(y, x), x), 'x && x && y'],
  ])('rewrites %s', (_case, node, expected) => {
    expect(normalized(node)).toBe(expected);
  });
});

describe('normalizing statements', () => {
  it('rewrites a lone statement without wrapping it in a block', () => {
    const node = when(not(x), block(call('a')), block(call('b')));

    expect(normalized(node)).toBe('if (x) { b; } else { a; }');
  });

  it('keeps the block when a lone statement becomes two', () => {
    const node = when(x, block(returns(y)), block(call('b')));

    expect(normalized(node)).toBe('{ if (x) { return y; } b; }');
  });

  it('merges a boolean return written without ranges', () => {
    const node = block(
      when(binary('<', x, y), returns(literal('true'))),
      returns(literal('false')),
    );

    expect(normalize(node).rewrites).toEqual([
      { rewrite: 'boolean-literal-return', range: undefined },
    ]);
  });
});

describe('suggesting simpler forms', () => {
  it('suggests nothing for a term that has no place in a file', () => {
    const twice = not(not(binary('>', x, y)));

    expect(simplerForms(twice, { booleanContext: false })).toEqual([]);
  });
});

describe('writing a fix from the source text', () => {
  it('finds a leaf of the form that has no place in the file by its text', () => {
    const root = withRange(not(withRange(name('a'), [1, 2])), [0, 2]);
    const form = withRange(not(name('a')), [0, 2]);

    expect(exactFixText({ root, form, source: '!a' })).toBe('!a');
  });
});
