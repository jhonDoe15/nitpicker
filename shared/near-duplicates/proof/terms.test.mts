import { describe, expect, it } from 'vitest';
import { key, term } from '../../logic/terms.mts';
import type { Term } from '../../logic/typed/term-types.mts';
import { make } from '../tree/nodes.mts';
import type { TreeFields, TreeNode } from '../tree/tree-types.mts';
import { identifier, memberOf } from '../test-support/trees.mts';
import { logicTerm } from './terms.mts';
import type { TermContext } from './terms.mts';

const CONTEXT: TermContext = {
  locals: new Map<string, Term>(),
  parameters: new Map([['p', term('name', '$p0')]]),
  strictEquality: false,
};

function literal(literalKind: string, value: string): TreeNode {
  return make('literal', [], { literal: literalKind, value });
}

function number(value: string): TreeNode {
  return literal('number', value);
}

function binary(value: string, operands: TreeNode[], fields: TreeFields = {}): TreeNode {
  return make('binary', operands, { ...fields, value });
}

function printed(node: TreeNode, overrides: Partial<TermContext> = {}): string | undefined {
  const built = logicTerm(node, { ...CONTEXT, ...overrides });
  return built === undefined ? undefined : key(built);
}

const BOUND = identifier('p', 'bound');
const FREE = identifier('a');
const P = 'name:"$p0"';
const A = 'name:"free:a"';

describe('logicTerm literals', () => {
  it.each([
    ['0x1f', 'literal:"31"'],
    ['0b101', 'literal:"5"'],
    ['017', 'literal:"15"'],
    ['12l', 'literal:"12"'],
    ['1.5d', 'literal:"1.5"'],
    ['99999999999999999999', undefined],
    ['0.1f', undefined],
  ])('reads the number %s', (text, expected) => {
    expect(printed(number(text))).toBe(expected);
  });

  it('keeps a string apart from a literal of another kind', () => {
    expect(printed(literal('string', 'x'))).toBe('literal:"\\"string:x\\""');
    expect(printed(make('literal', [], { value: 'x' }))).toBe('literal:"\\":x\\""');
  });
});

describe('logicTerm names and calls', () => {
  it.each([
    ['a parameter', BOUND, P],
    ['a name from outside', FREE, A],
    ['a bound name with no declaration', identifier('q', 'bound'), undefined],
    ['a bound name with no spelling', make('name', [], { binding: 'bound' }), undefined],
    ['an expression that is not a cast', make('expression', [FREE], { value: 'array' }), undefined],
    ['a node kind with no meaning', make('lambda', [FREE]), undefined],
    ['a node over an unreadable child', make('member', [make('lambda')]), undefined],
  ])('reads %s', (_name, node, expected) => {
    expect(printed(node)).toBe(expected);
  });

  const call = (callee: TreeNode) => make('call', [callee, FREE, BOUND]);
  const smaller = `(conditional (binary:"<=" ${A} ${P}) ${A} ${P})`;

  it.each([
    ['min', identifier('min')],
    ['a name known only by its value', make('name', [], { binding: 'free', value: 'min' })],
    ['Math.min', memberOf(identifier('Math'), 'min')],
    [
      'Math known only by its value',
      memberOf(make('name', [], { binding: 'free', value: 'Math' }), 'min'),
    ],
  ])('turns a call of %s into a conditional', (_name, callee) => {
    expect(printed(call(callee))).toBe(smaller);
  });

  it('leaves a call on an unnamed owner as a call', () => {
    const callee = memberOf(make('name', [], { binding: 'free' }), 'min');

    expect(printed(call(callee))).toBe(`(call (member:"min" name:"free:undefined") ${A} ${P})`);
  });
});

describe('logicTerm operators', () => {
  it('names integer arithmetic', () => {
    const context = {
      ...CONTEXT,
      parameters: new Map([['p', { ...term('name', '$p0'), integer: true as const }]]),
    };
    const read = logicTerm(binary('+', [BOUND, number('1')]), context);

    expect([read?.kind, read?.value, read?.integer]).toEqual(['name', '#value $p0 + 1', true]);
  });

  it('compares a character literal by its code point', () => {
    const compared = binary('<', [literal('char', "'a'"), BOUND]);

    expect(printed(compared)).toBe(`(binary:"<" literal:"97" ${P})`);
  });

  it('keeps an escaped character literal as text', () => {
    const compared = binary('<', [literal('char', "'\\n'"), BOUND]);

    expect(printed(compared)).toBe(
      `(binary:"<" literal:${JSON.stringify(JSON.stringify("char:'\\n'"))} ${P})`,
    );
  });

  it.each([
    ['&&', `(logical:"&&" ${A} ${P})`],
    ['==', `(binary:"===" ${A} ${P})`],
  ])('reads %s under strict equality', (operator, expected) => {
    expect(printed(binary(operator, [FREE, BOUND]), { strictEquality: true })).toBe(expected);
  });

  it('refuses an operator with a single operand', () => {
    expect(printed(binary('+', [FREE]))).toBeUndefined();
  });

  it('gives an identity test one name whichever way round it is written', () => {
    const forward = printed(binary('is', [FREE, number('1')]));
    const backward = printed(binary('is', [number('1'), FREE]));
    const negated = printed(binary('is not', [FREE, number('1')]));

    expect([forward, backward, negated]).toEqual([
      'name:"#opaque is free:a number:1"',
      forward,
      `(unary:"!" ${String(forward)})`,
    ]);
  });

  it.each([
    ['!', `(unary:"!" ${A})`],
    ['~', undefined],
  ])('reads the unary %s', (operator, expected) => {
    expect(printed(make('unary', [FREE], { value: operator }))).toBe(expected);
  });

  it('wraps an unstable value in a call', () => {
    expect(printed({ ...FREE, unstable: true })).toBe(`(call ${A})`);
  });
});
