import { describe, expect, it } from 'vitest';
import { classifyTestRuntime, EDGE_KINDS } from './classify.mts';

const edge = (target: string) => ({ target, kind: EDGE_KINDS.RUNTIME });

describe('a module reached by two ways', () => {
  it('is counted once among the modules a test runs', () => {
    const edges = new Map([
      ['t', [edge('a'), edge('b'), edge('a')]],
      ['a', [edge('c')]],
      ['b', [edge('c')]],
      ['c', [edge('d')]],
    ]);
    const found = classifyTestRuntime('t', { edges, isProduction: (node) => node === 'd' });

    expect([found.category, found.runtimeProductionModules]).toEqual([
      'transitive-production-runtime',
      ['d'],
    ]);
  });
});
