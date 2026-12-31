import { describe, expect, it } from 'vitest';
import {
  binary,
  block,
  call,
  free,
  functionOf,
  local,
  member,
  node,
  NONE,
  num,
} from '../decided/test-support/flow-nodes.mts';
import type { FlowNode } from '../decided/typed/decided-types.mts';
import { decidedIn } from './test-support/decided-in.mts';

const x = local('x');
const y = local('y');
const opaque = node('expression', { value: 'spread: x' });
const bool = (value: FlowNode) => call(free('bool'), value);

function reasons(root: FlowNode, file = 'app/rules.py'): string[] {
  const tree = functionOf(node('evaluate', { start: 1 }, root));
  return decidedIn(tree, file)
    .filter(({ part }) => part === 'value')
    .map(({ condition, verdict, reason }) => `${condition} is ${verdict}: ${reason}`);
}

describe('the values a condition coerces to a boolean', () => {
  it('are decided by the test of the conditional around them', () => {
    expect(reasons(node('conditional', {}, x, bool(x), y))).toEqual([
      'bool(x) is true: it is only reached when `x` is true',
    ]);
  });

  it('name a test without source text by its place', () => {
    const silent: FlowNode = { kind: 'name', value: 'x', binding: 'bound', children: [] };
    expect(reasons(node('conditional', {}, silent, bool(x), y))).toEqual([
      'bool(x) is true: it is only reached when `the test before it` is true',
    ]);
  });

  it('know nothing after a test that cannot be read, or a call that may change it', () => {
    const reset = call(free('reset'));
    const on = member(x, 'on');
    const show = (...values: FlowNode[]) => call(free('show'), ...values);
    expect(reasons(node('conditional', {}, opaque, bool(x), y))).toEqual([]);
    expect(reasons(node('conditional', {}, on, show(reset, bool(on)), y))).toEqual([]);
    expect(reasons(node('conditional', {}, on, show(bool(on), reset), y))).toEqual([
      'bool(x.on) is true: it is only reached when `x.on` is true',
    ]);
  });

  it('are found in a list of thousands of values and in a chain as deep', () => {
    const many = Array.from({ length: 15_000 });
    const list = call(free('listOf'), ...many.map(() => num('1')), bool(x));
    const chain = many.reduce<FlowNode>(
      (left) => node('binary', { value: '+' }, left, num('1')),
      bool(x),
    );
    const found = ['bool(x) is true: it is only reached when `x` is true'];
    expect(reasons(node('conditional', {}, x, list, y))).toEqual(found);
    expect(reasons(node('conditional', {}, x, chain, y))).toEqual(found);
  });

  it('are left to the statements where an `if` holds them in a block', () => {
    const converted = node('evaluate', { start: 3 }, bool(x));
    const tree = functionOf(node('if', { start: 2 }, x, block(converted), NONE));
    expect(decidedIn(tree, 'app/rules.py').map(({ part }) => part)).toEqual(['value']);
  });
});
