import { describe, expect, it } from 'vitest';
import { solverBudget } from '../../../logic/sync/budget.mts';
import { binary, call, local, node, NONE, num } from '../test-support/flow-nodes.mts';
import { flowOf } from '../test-support/flow-scope.mts';
import { memo } from '../typed/memo.mts';
import type { FlowNode, Scan } from '../typed/decided-types.mts';
import { probeSlips } from './probe.mts';

const INT: Pick<FlowNode, 'bits' | 'signed'> = { bits: 32, signed: true };
const COMPARER = 'compare(int,int)';
const UNREADABLE = node('lambda', { text: '() -> 0' });

function typed(value: FlowNode): FlowNode {
  return { ...value, ...INT };
}

function difference(left: FlowNode, right: FlowNode): FlowNode {
  return typed(binary('-', left, right));
}

function scanOf(unitName = 'f()'): Scan {
  const flow = flowOf({ remainders: true });
  return {
    scope: flow.scope,
    flow,
    unitName,
    found: [],
    slips: [],
    probed: memo(),
    checked: new Set(),
    coerced: new Set(),
    slipsOnly: true,
    solver: solverBudget(),
    parameters: new Set(['a', 'b']),
  };
}

function subjects(root: FlowNode, unitName?: string): string[] {
  return probeSlips(scanOf(unitName), root, []).map(({ subject }) => subject);
}

describe('a slip probe', () => {
  it('reports a difference of constants that overflows', () => {
    const root = binary('<', difference(typed(num('-2147483648')), typed(num('1'))), num('0'));

    expect(subjects(root)).toEqual([
      '`-2147483648 - 1 < 0` does not compare the operands: the subtraction overflows',
    ]);
  });

  it('names no input when the operand is the answer of a call', () => {
    const answer = typed(call(local('a')));
    const root = binary('<', difference(answer, typed(num('1'))), num('0'));

    expect(subjects(root)).toEqual([
      '`a() - 1 < 0` does not compare the operands: the subtraction overflows for some inputs',
    ]);
  });

  it.each([
    [
      'a difference with an operand it cannot read',
      binary('<', difference(UNREADABLE, NONE), num('0')),
    ],
    [
      'a remainder of a value without a width',
      binary('==', binary('%', local('a'), num('2')), num('1')),
    ],
    [
      'an absolute value of an argument it cannot read',
      binary(
        '%',
        typed(node('call', { operation: 'abs' }, NONE, typed(UNREADABLE))),
        typed(num('8')),
      ),
    ],
  ])('reports nothing for %s', (_name, root) => {
    expect(subjects(root)).toEqual([]);
  });

  it('reports nothing for a returned difference it cannot read', () => {
    const root = node('return', {}, difference(UNREADABLE, NONE));

    expect(subjects(root, COMPARER)).toEqual([]);
  });
});
