import { describe, expect, it } from 'vitest';
import { coercionSites } from './coercions.mts';
import { block, call, free, local, member, node, num, binary } from './test-support/flow-nodes.mts';
import { flowOf } from './test-support/flow-scope.mts';
import type { FlowNode } from './typed/decided-types.mts';

const x = local('x');
const y = local('y');
const bool = call(free('bool'), x);
const opaque = node('expression', { value: 'spread: x' });
const trueEquals = (subject: FlowNode) =>
  call(member(member(free('Boolean'), 'TRUE'), 'equals'), subject);

function reasons(root: FlowNode): string[][] {
  return coercionSites(root, flowOf()).map(({ facts }) => facts.map(({ reason }) => reason));
}

describe('the values a condition coerces to a boolean', () => {
  it('reads `Boolean.TRUE.equals` of a reference it can convert', () => {
    expect(reasons(trueEquals(x))).toEqual([[]]);
  });

  it('passes over `Boolean.TRUE.equals` of a reference it cannot convert', () => {
    expect(reasons(trueEquals(member(opaque, 'y')))).toEqual([]);
  });

  it.each([
    ['its else branch', node('if', {}, x, bool, block())],
    ['its then branch', node('if', {}, x, block(), bool)],
  ])('leaves an `if` with a block as %s to the statements', (_name, root) => {
    expect(reasons(root)).toEqual([]);
  });

  it('names a test without source text by its place', () => {
    const test = binary('>', x, num('0'));
    const silent: FlowNode = { kind: 'binary', value: '>', children: test.children };

    expect(reasons(node('conditional', {}, silent, bool, x))).toEqual([
      ['it is only reached when `the test before it` is true'],
    ]);
  });

  it('forgets the tests before a call that runs ahead of the coercion', () => {
    const test = binary('&&', x, y);
    const show = (...values: FlowNode[]) => call(free('show'), ...values);
    const reset = call(free('reset'));
    const arm = (value: FlowNode) => node('conditional', {}, member(x, 'on'), value, y);

    expect(reasons(binary('&&', binary('&&', test, reset), bool))).toEqual([
      ['it is only reached when `x` is true', 'it is only reached when `y` is true'],
    ]);
    expect(reasons(arm(show(reset, bool)))).toEqual([[]]);
    expect(reasons(arm(show(bool, reset)))).toHaveLength(1);
    expect(reasons(arm(show(bool, reset)))[0]).toHaveLength(1);
  });

  it('reads a list of thousands of values and a chain as deep without a copy per value', () => {
    const list = call(free('listOf'), ...Array.from({ length: 30_000 }, () => num('1')), bool);
    const chain = Array.from({ length: 30_000 }).reduce<FlowNode>(
      (left) => binary('+', left, num('1')),
      bool,
    );

    expect(reasons(list)).toEqual([[]]);
    expect(reasons(chain)).toEqual([[]]);
  });

  it('knows nothing from a test it cannot convert', () => {
    expect(reasons(node('conditional', {}, opaque, bool, x))).toEqual([[]]);
  });
});
