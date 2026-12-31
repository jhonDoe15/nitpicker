import { describe, expect, it } from 'vitest';
import { resultSlipFindings } from '../test-support/condition-findings.mts';
import { resultSlipsIn, typedFunction, unitOf } from '../test-support/decided-in.mts';
import {
  binary,
  call,
  free,
  functionOf,
  local,
  member,
  node,
  num,
} from '../test-support/flow-nodes.mts';
import type { FlowNode } from '../typed/decided-types.mts';

const KOTLIN = 'src/A.kt';
const SIGN = 'sign';
const MISSED = 'missed';
const a = local('a');
const b = local('b');
const one = num('1');
const zero = num('0');
const compareTo = call(member(a, 'compareTo'), b);

function negative(operand: FlowNode): FlowNode {
  return node('unary', { value: '-', text: `-${String(operand.text)}` }, operand);
}

function kinds(tree: FlowNode, file: string): string[] {
  return resultSlipsIn(tree, file).map(({ subject }) =>
    subject.includes('sign-only') ? SIGN : MISSED,
  );
}

describe('a sign-only comparison result', () => {
  it.each([
    ['== 1', '==', one, [SIGN]],
    ['== 0', '==', zero, []],
    ['> 0L', '>', num('0L'), []],
    ['> 1', '>', one, [SIGN]],
    ['>= 2', '>=', num('2'), [SIGN]],
    ['>= 1', '>=', one, []],
    ['< -1', '<', negative(one), [SIGN]],
    ['<= -2', '<=', negative(num('2')), [SIGN]],
    ['<= -1', '<=', negative(one), []],
    ['== - -1', '==', negative(negative(one)), [SIGN]],
    ['== an empty number', '==', num(''), []],
    ['== an unreadable number', '==', num('1e999'), []],
    ['== a name', '==', b, []],
    ['== a minus without an operand', '==', node('unary', { value: '-' }), []],
    ['+ 1', '+', one, []],
  ])('is judged for compareTo %s', (_name, operator, other, expected) => {
    expect(kinds(functionOf(binary(operator, compareTo, other)), KOTLIN)).toEqual(expected);
  });

  it.each(['<', '=='])('is judged with the number before %s', (operator) => {
    expect(kinds(functionOf(binary(operator, one, compareTo)), KOTLIN)).toEqual([SIGN]);
  });

  it.each([
    ['one operand', node('binary', { value: '==' }, compareTo)],
    ['no operator', node('binary', {}, compareTo, one)],
  ])('is not judged in a comparison with %s', (_name, comparison) => {
    expect(kinds(functionOf(comparison), KOTLIN)).toEqual([]);
  });

  it('is named by its method when the comparison has no text', () => {
    const comparison = node('binary', { value: '==' }, compareTo, one);

    expect(resultSlipsIn(functionOf(comparison), KOTLIN)[0]?.subject).toBe(
      '`compareTo` compares a sign-only result with a value other than 0: `compareTo` may return any positive or negative number',
    );
  });

  it('is told apart by its line when the comparison has no text', () => {
    const comparison = node('binary', { value: '==', start: 4 }, compareTo, one);
    const context = { analyzerName: 'facts', isExcepted: () => false };
    const units = [unitOf(functionOf(comparison), KOTLIN)];

    expect(resultSlipFindings(units, context).map(({ identity }) => identity)).toEqual([
      'result-slip:src/A.kt#f():4#1',
    ]);
  });

  const compared = (callee: FlowNode): FlowNode => binary('==', call(callee, a, b), one);
  const COMPARATOR = '(a: T, b: T) => number';

  it.each([
    ['a comparator of that type', 'a.ts', { compare: COMPARATOR }, local('compare'), [SIGN]],
    ['an untyped function', 'a.ts', {}, local('compare'), []],
    ['a function not named to compare', 'a.ts', { add: COMPARATOR }, local('add'), []],
    ['a callee that is no name', 'a.ts', {}, node('lambda', { text: 'f' }), []],
    ['a Kotlin function of its own', KOTLIN, {}, free('compare'), []],
    [
      'a Kotlin helper',
      KOTLIN,
      {},
      node('name', { value: 'compareValues', text: 'util.compareValues', binding: 'free' }),
      [SIGN],
    ],
    ['a collator', KOTLIN, { c: 'Collator' }, member(local('c'), 'compare'), [SIGN]],
    ['an unknown owner', KOTLIN, {}, member(a, 'compare'), []],
    ['a computed owner', KOTLIN, {}, member(call(member(a, 'get')), 'compare'), []],
  ])('is read for %s', (_name, file, types, callee, expected) => {
    expect(kinds(typedFunction(types, compared(callee)), file)).toEqual(expected);
  });
});

describe('a search result tested as if 0 meant none', () => {
  const s = local('s');
  const found = call(member(s, 'indexOf'), b);
  const missed = binary('>', found, zero);

  it.each([
    ['a.ts', s, 'indexOf', {}],
    ['a.py', s, 'find', {}],
    ['a.go', free('strings'), 'Index', {}],
    ['A.java', s, 'indexOf', { s: 'java.util.List' }],
    ['A.kt', s, 'indexOf', {}],
  ])('is found in %s', (file, owner, search, types) => {
    const test = binary('>', call(member(owner, search), b), zero);

    expect(kinds(typedFunction(types, test), file)).toEqual([MISSED]);
  });

  it.each([
    ['a Go method of a value', 'a.go', binary('>', call(member(a, 'Index'), b), zero)],
    [
      'a Go method of a computed owner',
      'a.go',
      binary('>', call(member(call(member(a, 'get')), 'Index'), b), zero),
    ],
    ['a Java method of an unknown owner', 'A.java', missed],
    ['a plain function', 'a.ts', binary('>', call(free('indexOf'), b), zero)],
  ])('is not read for %s', (_name, file, test) => {
    expect(kinds(functionOf(test), file)).toEqual([]);
  });

  const item = (value: string, ...given: FlowNode[]) => call(member(a, value), ...given);

  it.each([
    ['reads index 0', node('index', { text: 'a[0]' }, a, zero), []],
    ['reads index 1', node('index', { text: 'a[1]' }, a, one), [MISSED]],
    ['gets item 0', item('get', zero), []],
    ['gets item 1', item('get', one), [MISSED]],
    ['takes the first item', item('first'), []],
    ['asks for the first item of something', item('first', b), [MISSED]],
    ['tests the same search for 0', binary('==', found, zero), []],
  ])('is looked for beside code that %s', (_name, other, expected) => {
    expect(kinds(functionOf(missed, other), 'a.ts')).toEqual(expected);
  });
});
