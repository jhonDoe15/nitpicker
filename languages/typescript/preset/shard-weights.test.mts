import { describe, expect, it } from 'vitest';
import {
  blendReports,
  ownCosts,
  weightsFromSeconds,
} from '../../../scripts/shard-weights/weights.mts';
import { fieldOf, listOf, numberOr, textOf } from '../../../shared/values/readers.mts';
import { configuredAnalyzers } from './diff/configured-analyzers.mts';

const packageAnalyzers = listOf(configuredAnalyzers({})).map((analyzer) => ({
  name: textOf(fieldOf(analyzer, 'name')),
  shardWeight: numberOr(fieldOf(analyzer, 'shardWeight'), Number.NaN),
}));
const weights = new Map(
  packageAnalyzers.map(({ name, shardWeight }): [string, number] => [name, shardWeight]),
);

function weight(name: string): number {
  return weights.get(name) ?? Number.NaN;
}

describe('shard weights', () => {
  it('gives every analyzer an explicit positive integer weight', () => {
    expect(
      packageAnalyzers.map(({ name, shardWeight }) => [
        name,
        Number.isInteger(shardWeight) && shardWeight > 0,
      ]),
    ).toEqual(packageAnalyzers.map(({ name }) => [name, true]));
  });

  it('ranks the test-running analyzers above the static ones', () => {
    expect(weight('mutation')).toBeGreaterThan(weight('coverage'));
    expect(weight('coverage')).toBeGreaterThan(weight('eslint-errors'));
    const cheap = ['duplicates', 'structure', 'dead-code'];
    expect(cheap.map((name) => [name, weight('coverage') > weight(name)])).toEqual(
      cheap.map((name) => [name, true]),
    );
    expect(Math.max(...weights.values())).toBe(weight('mutation'));
  });

  it('weights crap as the small step it adds on top of coverage', () => {
    expect(weight('crap')).toBeLessThan(weight('coverage') / 2);
  });

  it('weights the full lint above the focused lint checks', () => {
    const focused = ['eslint-errors', 'eslint-logging', 'eslint-module-effects'];
    expect(focused.map((name) => [name, weight('eslint-lint') > weight(name)])).toEqual(
      focused.map((name) => [name, true]),
    );
  });
});

describe('weight measurement helpers', () => {
  it('subtracts dependency time to get an analyzer own cost', () => {
    const analyzers = [{ name: 'coverage' }, { name: 'crap', dependencies: ['coverage'] }];
    expect(ownCosts(analyzers, { coverage: 10, crap: 12 })).toEqual({ coverage: 10, crap: 2 });
    expect(ownCosts(analyzers, { coverage: 10, crap: 9 })).toEqual({ coverage: 10, crap: 0 });
  });

  it('scales the heaviest to 100 and never rounds a weight to zero', () => {
    expect(weightsFromSeconds({ slow: 50, fast: 0.1, none: 0 })).toEqual({
      slow: 100,
      fast: 1,
      none: 1,
    });
  });

  it('blends fixtures by share of total so project size does not dominate', () => {
    const small = { costs: { slow: 3, fast: 1 } };
    const large = { costs: { slow: 300, fast: 100 } };
    expect(blendReports([small, large])).toEqual(blendReports([small]));
  });
});
