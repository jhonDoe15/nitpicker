import { describe, expect, it } from 'vitest';
import { binary, block, free, local, node, NONE, num } from '../test-support/flow-nodes.mts';
import { flowOf } from '../test-support/flow-scope.mts';
import { sourceOf } from './exits.mts';
import { loopEntry } from './loops.mts';
import { lambdaStatements } from './nested.mts';
import { sitesIn } from './sites.mts';

const opaque = node('expression', { value: 'spread: x', text: '...x' });
const kotlin = () => flowOf({ kotlin: true });

describe('the source of a node', () => {
  it('is empty for a node with neither text nor value', () => {
    expect(sourceOf(node('this'))).toBe('');
  });
});

describe('what entering a loop says', () => {
  it('learns nothing from a range bound it cannot read', () => {
    const range = binary('..', opaque, num('9'));
    const loop = node('foreach', { start: 1 }, NONE, local('i'), range, block());

    expect(loopEntry(loop, kotlin()).facts).toEqual([]);
  });

  it('learns nothing from a test it cannot read', () => {
    const loop = node('while', { start: 1 }, opaque, block());

    expect(loopEntry(loop, kotlin())).toEqual({ test: opaque, facts: [] });
  });
});

describe('the statements of a lambda', () => {
  const parameters = node('parameters');

  it('are none without a body', () => {
    expect(lambdaStatements(node('lambda', {}, parameters))).toEqual([]);
  });

  it('are the body when it is a statement', () => {
    const body = node('return');

    expect(lambdaStatements(node('lambda', {}, parameters, body))).toEqual([body]);
  });

  it('evaluate a body that is an expression', () => {
    const body = local('x');

    expect(lambdaStatements(node('lambda', {}, parameters, body))).toEqual([
      { kind: 'evaluate', children: [body] },
    ]);
  });
});

describe('the sites inside a conditional', () => {
  it('learns nothing about its branches from a test it cannot read', () => {
    const chain = binary('&&', free('a'), free('b'));
    const root = node('conditional', {}, opaque, chain, local('y'));

    expect(sitesIn(root, flowOf()).map(({ node: found, extra }) => [found, extra])).toEqual([
      [opaque, []],
      [chain, []],
    ]);
  });
});
