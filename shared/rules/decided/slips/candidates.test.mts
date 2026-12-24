import { describe, expect, it } from 'vitest';
import { binary, local, num } from '../test-support/flow-nodes.mts';
import { slipCandidates } from './candidates.mts';

const x = local('x');

function kinds(divisor: string, remainder: string): string[] {
  const found = binary('==', binary('%', x, num(divisor)), num(remainder));
  return slipCandidates(found, 'f()').map(({ kind }) => kind);
}

describe('a remainder compared with a positive number', () => {
  it('is a candidate', () => {
    expect(kinds('2', '1')).toEqual(['remainder']);
  });

  it.each([
    ['a divisor that is no whole number', '2.5', '1'],
    ['a remainder that is not positive', '2', '0'],
  ])('is not one with %s', (_name, divisor, remainder) => {
    expect(kinds(divisor, remainder)).toEqual([]);
  });

  it('is not one with a divisor that is no literal', () => {
    const found = binary('==', binary('%', x, local('n')), num('1'));

    expect(slipCandidates(found, 'f()')).toEqual([]);
  });
});
