import { describe, expect, it } from 'vitest';
import { shorterIn, typedFunction } from '../test-support/decided-in.mts';
import {
  binary,
  block,
  call,
  free,
  local,
  member,
  node,
  NONE,
  num,
} from '../test-support/flow-nodes.mts';
import type { FlowNode } from '../typed/decided-types.mts';

const a = local('a');
const b = local('b');
const c = local('c');
const n = local('n');
const u = local('u');
const TYPES = { a: 'boolean', b: 'boolean', c: 'boolean', n: 'int', x: 'double', u: 'User' };
const LOWER = new Set(['||']);

function inside(operand: FlowNode, operator: string): string {
  const isLoose = operator === '&&' && LOWER.has(String(operand.value));
  return isLoose ? `(${String(operand.text)})` : String(operand.text);
}

function joined(operator: string, left: FlowNode, right: FlowNode): FlowNode {
  const text = `${inside(left, operator)} ${operator} ${inside(right, operator)}`;
  return node('binary', { value: operator, text }, left, right);
}

const and = (left: FlowNode, right: FlowNode): FlowNode => joined('&&', left, right);
const or = (left: FlowNode, right: FlowNode): FlowNode => joined('||', left, right);

function not(operand: FlowNode): FlowNode {
  const text = operand.kind === 'binary' ? `(${String(operand.text)})` : String(operand.text);
  return node('unary', { value: '!', text: `!${text}` }, operand);
}

function above(bound: number, value: FlowNode = n): FlowNode {
  return binary('>', value, num(String(bound)));
}

function range(low: number, high: number): FlowNode {
  return and(binary('>=', n, num(String(low))), binary('<', n, num(String(high))));
}

function tested(condition: FlowNode): FlowNode {
  return node('if', { start: 3 }, condition, block(node('return', { start: 4 })), NONE);
}

function forms(condition: FlowNode, file?: string): string[] {
  const tree = typedFunction(TYPES, tested(condition));
  return shorterIn(tree, file).map(({ form }) => form);
}

function withoutText(tree: FlowNode): FlowNode {
  const { text: _text, ...rest } = tree;
  return tree.kind === 'binary' || tree.kind === 'unary' ? rest : tree;
}

describe('a shorter condition that means the same', () => {
  it.each([
    ['an implied operand of &&', and(above(3), above(5)), 'n > 5'],
    ['an implying operand of ||', or(above(5), above(3)), 'n > 3'],
    ['a complement merge', or(and(a, b), and(a, not(b))), 'a'],
    ['adjacent ranges', or(range(0, 10), range(10, 20)), 'n >= 0 && n < 20'],
    ['overlapping ranges', or(range(0, 12), range(10, 20)), 'n >= 0 && n < 20'],
    ['consensus', or(or(and(b, c), and(a, b)), and(not(a), c)), 'a && b || !a && c'],
    ['a dual complement merge', and(or(a, b), or(a, not(b))), 'a'],
    ['an operand beside a looser one', and(or(a, b), and(above(3), above(5))), '(a || b) && n > 5'],
    ['a negated chain', and(not(or(a, b)), and(above(3), above(5))), '!(a || b) && n > 5'],
    ['absorption of a negation', or(a, and(not(a), b)), 'a || b'],
  ])('is written for %s', (_title, condition, form) => {
    expect(forms(condition)).toEqual([form]);
  });

  it('names the later operand that implies the dropped one', () => {
    const [found] = shorterIn(typedFunction(TYPES, tested(and(above(3), above(5)))));

    expect(found?.reason).toBe('`n > 5` later in the same `&&` implies it');
  });

  it('keeps the guard of a member read and drops the implied read', () => {
    const size = member(u, 'size');
    const guard = binary(
      '!=',
      u,
      node('literal', { literal: 'null', value: 'null', text: 'null' }),
    );

    expect(forms(and(and(guard, above(3, size)), above(5, size)))).toEqual([
      'u != null && u.size > 5',
    ]);
    expect(forms(or(and(guard, above(3, size)), guard))).toEqual([]);
  });

  it.each([
    ['fractions, which may be NaN', and(not(binary('<', local('x'), num('5'))), above(3, b))],
    [
      'a call that may answer differently',
      or(and(a, call(free('next'))), and(a, not(call(free('next'))))),
    ],
    ['operands that earlier ones decide', and(above(5), above(3))],
    ['a repeated operand', or(or(a, b), a)],
  ])('is not written for %s', (_title, condition) => {
    expect(forms(condition)).toEqual([]);
  });

  it('is not searched in a condition with more than six different operands', () => {
    const merged = or(and(a, b), and(a, not(b)));
    const flags = ['d', 'e', 'f', 'g', 'h'].map(local);

    expect(forms(flags.slice(0, 1).reduce(or, merged))).toEqual(['a || d']);
    expect(forms(flags.reduce(or, merged))).toEqual([]);
  });
});

describe('the text of a shorter condition', () => {
  const written = or(above(1), and(not(above(1)), b));

  it('is rendered for a condition without source text or with a cut one', () => {
    const cut = { ...written, text: `${'a'.repeat(60)}...` };

    const texts = [withoutText(written), cut].flatMap((condition) =>
      shorterIn(typedFunction(TYPES, tested(condition))),
    );

    expect(texts.map(({ condition, form }) => [condition, form])).toEqual([
      ['n > 1 || !(n > 1) && b', 'n > 1 || b'],
      ['n > 1 || !(n > 1) && b', 'n > 1 || b'],
    ]);
  });

  it('has the operators of Python in Python', () => {
    expect(forms(or(above(1), and(node('unary', { value: 'not' }, above(1)), b)), 'a.py')).toEqual(
      [],
    );
    expect(forms(withoutText(written), 'a.py')).toEqual(['n > 1 or b']);
  });

  it('is left out for an operand without source text', () => {
    const ready = node('member', { value: 'ready' }, u);

    expect(forms(or(ready, and(not(ready), b)))).toEqual([]);
  });
});
