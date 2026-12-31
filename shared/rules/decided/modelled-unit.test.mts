import { describe, expect, it } from 'vitest';
import { modelledUnit, sharedTables } from './modelled-unit.mts';
import { call, check, free, functionOf, local } from './test-support/flow-nodes.mts';

const x = local('x');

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
