import { describe, expect, it } from 'vitest';
import { decidedConditions } from './decided.mts';
import { modelledUnit, sharedTables } from './decided-conditions.mts';
import {
  block,
  call,
  check,
  free,
  functionOf,
  local,
  node,
  NONE,
} from './test-support/flow-nodes.mts';

const PYTHON = {
  looseBooleans: true,
  unbounded: true,
  kotlin: false,
  references: false,
  go: false,
  remainders: false,
  slipsOnly: false,
} as const;

const x = local('x');
const bool = call(free('bool'), x);

describe('a boolean conversion that earlier guards decide', () => {
  it('reports a Python `bool(x)` whose value is already known', () => {
    const converted = node('declare', { start: 3 }, NONE, local('y'), bool);
    const guard = node('if', { start: 2 }, x, block(converted), NONE);
    const found = decidedConditions(functionOf(guard), PYTHON);

    expect(
      found.map(({ node: site, part, verdict }) => [String(site.text), part, verdict]),
    ).toEqual([['bool(x)', 'value', 'true']]);
  });
});

describe('the tree of a Python unit', () => {
  it('gets value models and keeps its numbers without a width', () => {
    const size = call(free('len'), x);
    const unit = {
      id: 'f',
      file: 'app/rules.py',
      name: 'f()',
      final: false,
      tree: functionOf(check(size, 2)),
    };
    const modelled = modelledUnit(unit, sharedTables([unit]));
    const [test] = modelled.children[2]?.children[0]?.children ?? [];

    expect([test?.model, test?.bits]).toEqual(['size', undefined]);
  });
});
