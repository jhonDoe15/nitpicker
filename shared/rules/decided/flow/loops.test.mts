import { describe, expect, it } from 'vitest';
import { decidedConditions } from '../decided.mts';
import {
  binary,
  block,
  call,
  check,
  free,
  functionOf,
  local,
  node,
  NONE,
  num,
  str,
} from '../test-support/flow-nodes.mts';
import type { FlowNode } from '../typed/decided-types.mts';

const PYTHON = {
  looseBooleans: true,
  unbounded: true,
  kotlin: false,
  references: false,
  go: false,
  remainders: false,
  slipsOnly: false,
} as const;

const i = local('i');
const low = local('a');
const high = local('b');
const range = (...operands: FlowNode[]): FlowNode => call(free('range'), ...operands);
const minus = node('unary', { value: '-', text: '-1' }, num('1'));

function decided(iter: FlowNode, ...tests: FlowNode[]): string[] {
  const body = block(...tests.map((test, index) => check(test, index + 2)));
  const loop = node('foreach', { start: 1 }, NONE, i, iter, body);
  return decidedConditions(functionOf(loop), PYTHON).map(
    ({ node: found, verdict }) => `${String(found.text)} is ${verdict}`,
  );
}

describe('what a Python range says about its loop variable', () => {
  it.each([
    ['range(b)', range(high), [binary('<', i, num('0')), binary('>=', i, high)]],
    ['range(a, b)', range(low, high), [binary('<', i, low), binary('>=', i, high)]],
    ['range(a, b, 2)', range(low, high, num('2')), [binary('<', i, low), binary('>=', i, high)]],
    ['range(b, a, -1)', range(high, low, minus), [binary('<=', i, low), binary('>', i, high)]],
  ])('decides both bounds of %s', (_name, iter, tests) => {
    expect(decided(iter, ...tests)).toEqual(tests.map((test) => `${String(test.text)} is false`));
  });

  it.each([
    ['a step that is not a literal', range(low, high, local('s'))],
    ['a range without operands', range()],
    ['more operands than a range takes', range(low, high, num('1'), num('1'))],
    ['an operand it cannot read', range(node('expression', { value: 'spread: x' }))],
    ['a range that is a local name', call(local('range'), high)],
    ['another function', call(free('reversed'), high)],
    ['a bound that is not a number', range(str('x'))],
  ])('learns nothing from %s', (_name, iter) => {
    expect(decided(iter, binary('<', i, num('0')), binary('>=', i, high))).toEqual([]);
  });
});
