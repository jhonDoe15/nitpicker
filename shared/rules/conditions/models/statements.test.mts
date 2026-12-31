import { describe, expect, it } from 'vitest';
import {
  binary,
  block,
  call,
  check,
  free,
  functionOf,
  local,
  member,
  node,
  NONE,
  num,
  str,
} from '../test-support/flow-nodes.mts';
import type { FlowNode } from '../typed/decided-types.mts';
import { decidedIn, decidedInUnits, typedFunction, unitOf } from '../test-support/decided-in.mts';

const KOTLIN = 'src/A.kt';
const x = local('x');
const above = (limit: string) => binary('>', x, num(limit));
const opaque = node('expression', { value: 'spread: x', text: '...x' });

function reasons(file: string, ...statements: FlowNode[]): string[] {
  return decidedIn(functionOf(...statements), file).map(({ reason }) => reason);
}

describe('the fact an assignment states', () => {
  const declared = (value: string) => node('declare', { start: 1 }, NONE, x, num(value));

  it('names the value the variable is set to', () => {
    expect(reasons('src/A.java', declared('3'), check(above('0'), 2))).toEqual([
      '`x` is set to `3` on line 1',
    ]);
  });

  it('is unknown for a number it cannot read', () => {
    expect(reasons('src/A.java', declared('1e999'), check(above('0'), 2))).toEqual([]);
  });
});

describe('what a precondition call guarantees', () => {
  const evaluated = (callee: FlowNode, argument: FlowNode) =>
    node('evaluate', { start: 2 }, call(callee, argument));
  const present = check(binary('!=', x, node('literal', { literal: 'null', value: 'null' })), 3);

  it('reads a Kotlin standard call that has no source text', () => {
    const require = node('name', { value: '#require()' });

    expect(reasons(KOTLIN, evaluated(require, above('0')), check(above('0'), 3))).toEqual([
      'line 2 throws unless `x > 0`',
    ]);
  });

  it('reads a qualified library call', () => {
    const callee = member(free('java.util.Objects'), 'requireNonNull');

    expect(reasons(KOTLIN, evaluated(callee, x), present)).toEqual([
      'line 2 throws unless `x != null`',
    ]);
  });

  it.each([
    ['a callee that is no member', node('index', {}, x, x)],
    ['a member of an expression', member(node('this', { text: 'this' }), 'requireNonNull')],
  ])('learns nothing from %s', (_name, callee) => {
    expect(reasons(KOTLIN, evaluated(callee, x), present)).toEqual([]);
  });

  it('learns nothing from an assert it cannot read', () => {
    const assertion = node('statement', { value: 'assert', start: 1 }, opaque);

    expect(reasons(KOTLIN, assertion, check(above('0'), 2))).toEqual([]);
  });
});

describe('an `equals` call that is tested twice', () => {
  const a = local('a');
  const on = str('on');
  const character = node('literal', { literal: 'char', value: '1', text: "'1'" });
  const isDecided = (test: FlowNode, type = 'Object') =>
    decidedIn(typedFunction({ a: type }, check(test, 2), check(test, 3))).length > 0;
  const equals = (other: FlowNode) => call(member(a, 'equals'), other);

  it.each([
    ['the receiver and one argument', call(member(a, 'equals'), on), true],
    ['a receiver and two arguments', call(member(a, 'equals'), on, on), false],
    ['two arguments of `Objects`', call(member(free('java.util.Objects'), 'equals'), a, on), true],
    ['one argument of `Objects`', call(member(free('java.util.Objects'), 'equals'), on), false],
  ])('compares the values of %s: %s', (_name, test, expected) => {
    expect(isDecided(test)).toBe(expected);
  });

  it.each([
    ['a char with a `Character`', 'Character', character, true],
    ['a 32-bit number with an `Integer`', 'Integer', num('1'), true],
    ['a number without a width', 'Integer', num('1.5'), false],
    ['a type that is no box', 'Money', character, false],
    ['two names', 'Integer', local('b'), false],
  ])('compares the values of %s', (_name, type, other, expected) => {
    expect(isDecided(equals(other), type)).toBe(expected);
  });
});

describe('a call of a helper', () => {
  const y = local('y');
  const helper = {
    ...unitOf(typedFunction({ x: 'int' }, node('return', {}, above('10'))), 'app/a.py', 'isBig(n)'),
    final: true,
  };

  it('is decided by what the helper tests and shown as it is written', () => {
    const site = call(free('isBig'), y);
    const tree = typedFunction({ y: 'int' }, check(binary('>', y, num('20')), 2), check(site, 3));
    const guarded = typedFunction(
      { y: 'int' },
      check(binary('<=', y, num('20')), 2),
      check(site, 3),
    );

    expect(decidedInUnits([helper, unitOf(tree, 'app/a.py')])).toEqual([]);
    expect(
      decidedInUnits([helper, unitOf(guarded, 'app/a.py')]).map(({ condition, verdict }) => [
        condition,
        verdict,
      ]),
    ).toEqual([['isBig(y)', 'true']]);
  });
});

describe('a local Kotlin function named like a standard one', () => {
  it('guarantees nothing', () => {
    const shadow = node('statement', {
      value: 'function_declaration: private fun require(a: Boolean)',
    });
    const required = node(
      'evaluate',
      { start: 2 },
      call(node('name', { value: 'require' }), above('0')),
    );

    expect(reasons(KOTLIN, shadow, required, check(above('0'), 3))).toEqual([]);
  });
});

describe('a comparison in the arm of an enum constant without written text', () => {
  it('is decided by the constant', () => {
    const c = local('c');
    const label = node('member', { value: 'RED' }, free('Color'));
    const same = binary('==', c, member(free('Color'), 'RED'));
    const arm = node(
      'statement',
      { value: 'case', start: 3 },
      node('statement', { value: 'label' }, label),
      block(check(same, 4), node('break')),
    );
    const choice = node('statement', { value: 'switch', start: 2 }, c, arm);

    expect(decidedIn(typedFunction({ c: 'Color' }, choice)).map(({ verdict }) => verdict)).toEqual([
      'true',
    ]);
  });
});
