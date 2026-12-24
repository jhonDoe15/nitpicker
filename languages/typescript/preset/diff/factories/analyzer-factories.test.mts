import { describe, expect, it } from 'vitest';
import { applyLayout } from '../configured-analyzers.mts';
import { analyzerBodyOf } from '../typed/analyzer-factories.mts';

describe('analyzerBodyOf', () => {
  it('passes an analyzer through', () => {
    const analyzer = { name: 'sample', createInvocation: () => [] };

    expect(analyzerBodyOf(analyzer)).toBe(analyzer);
  });

  it.each([undefined, 'sample', { name: 'sample' }, { createInvocation: () => [] }])(
    'refuses %j',
    (value) => {
      expect(() => analyzerBodyOf(value)).toThrow(
        new TypeError('An analyzer factory must return an analyzer'),
      );
    },
  );
});

describe('applyLayout', () => {
  it('keeps a package analyzer that the rebuilt policy does not have', () => {
    const analyzers = [{ name: 'removed-analyzer', policyFromPackage: true }];

    expect(Reflect.apply(applyLayout, undefined, [analyzers, { exclude: ['a/**'] }, {}])).toEqual(
      analyzers,
    );
  });
});
