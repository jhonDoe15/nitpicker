import { describe, expect, it } from 'vitest';
import {
  binary,
  call,
  free,
  local,
  member,
  node,
  NONE,
  num,
} from '../../test-support/flow-nodes.mts';
import { flowOf, flowScope } from '../../test-support/flow-scope.mts';
import type { FlowNode } from '../../typed/decided-types.mts';
import { assignedFacts } from './assignments.mts';
import { withValueEquality } from './equals.mts';
import { isOpaqueComparison } from './opaque.mts';
import { preconditionFacts } from './preconditions.mts';

const x = local('x');
const above = binary('>', x, num('0'));
const opaque = node('expression', { value: 'spread: x' });

describe('the fact an assignment states', () => {
  const declared = (value: FlowNode) => node('declare', { start: 1 }, NONE, x, value);
  const literal = (value: string) => node('literal', { literal: 'number', value, text: value });

  it('names the value the variable is set to', () => {
    expect(assignedFacts(declared(literal('3')), flowOf()).map(({ reason }) => reason)).toEqual([
      '`x` is set to `3` on line 1',
    ]);
  });

  it('is unknown for a number it cannot read', () => {
    expect(assignedFacts(declared(literal('1e999')), flowOf())).toEqual([]);
  });
});

describe('the `equals` call that compares values', () => {
  const equals = (other: FlowNode) => call(member(local('a'), 'equals'), other);
  const kindFor = (type: string, other: FlowNode) =>
    withValueEquality(equals(other), flowScope({ types: new Map([['a', type]]) })).kind;
  const boxed = (literal: string, bits?: number) =>
    node('literal', {
      literal,
      value: '1',
      ...(bits === undefined ? {} : { bits, signed: true as const }),
    });

  it.each([
    ['the receiver and one argument', member(local('a'), 'equals'), 1, 'binary'],
    ['a receiver and two arguments', member(local('a'), 'equals'), 2, 'call'],
    [
      'two arguments of java.util.Objects',
      member(free('java.util.Objects'), 'equals'),
      2,
      'binary',
    ],
    ['one argument of java.util.Objects', member(free('java.util.Objects'), 'equals'), 1, 'call'],
  ])('reads %s', (_name, callee, count, kind) => {
    const word = node('literal', { literal: 'string', value: 'on', text: '"on"' });

    expect(
      withValueEquality(call(callee, ...Array.from({ length: count }, () => word)), flowScope())
        .kind,
    ).toBe(kind);
  });

  it('keeps a call that compares a number with a value of unknown type', () => {
    expect(withValueEquality(equals(boxed('char')), flowScope()).kind).toBe('call');
  });

  it.each([
    ['a char with a `Character`', 'Character', boxed('char'), 'binary'],
    ['a 32-bit number with an `Integer`', 'Integer', boxed('number', 32), 'binary'],
    ['a number without a width', 'Integer', boxed('number'), 'call'],
    ['a type that is no box', 'Money', boxed('char'), 'call'],
    ['two names', 'Integer', local('b'), 'call'],
  ])('reads %s', (_name, type, other, kind) => {
    expect(kindFor(type, other)).toBe(kind);
  });
});

describe('a comparison a solver cannot judge', () => {
  const java = flowScope({ references: true });
  const kotlin = flowScope({ references: true, kotlin: true });
  const names = [local('a'), local('b')] as const;

  it('is not an identity test against arithmetic', () => {
    const product = binary('*', local('a'), num('2'));

    expect(isOpaqueComparison(binary('==', product, local('b')), java)).toBe(false);
  });

  it.each([
    ['===', true],
    ['!==', false],
    ['&&', false],
  ])('judges Kotlin `%s` as %s', (operator, expected) => {
    expect(isOpaqueComparison(binary(operator, ...names), kotlin)).toBe(expected);
  });
});

describe('what a precondition call guarantees', () => {
  const reasons = (statement: FlowNode) =>
    preconditionFacts(statement, flowOf({ kotlin: true })).map(({ reason }) => reason);
  const evaluated = (callee: FlowNode, argument: FlowNode) =>
    node('evaluate', { start: 2 }, call(callee, argument));

  it('reads a Kotlin standard call that has no source text', () => {
    const require = node('name', { value: '#require()' });

    expect(reasons(evaluated(require, above))).toEqual(['line 2 throws unless `x > 0`']);
  });

  it('reads a qualified library call', () => {
    const callee = member(free('java.util.Objects'), 'requireNonNull');

    expect(reasons(evaluated(callee, x))).toEqual(['line 2 throws unless `x != null`']);
  });

  it.each([
    ['a callee that is no member', node('index', {}, x, x)],
    ['a member of an expression', member(node('this', { text: 'this' }), 'requireNonNull')],
  ])('learns nothing from %s', (_name, callee) => {
    expect(reasons(evaluated(callee, x))).toEqual([]);
  });

  it('learns nothing from an assert it cannot read', () => {
    expect(reasons(node('statement', { value: 'assert', start: 1 }, opaque))).toEqual([]);
  });
});
