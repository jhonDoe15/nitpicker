import { describe, expect, it } from 'vitest';
import { blendReports, median, ownCosts, weightsFromSeconds } from './weights.mts';

describe('the median of the timed runs', () => {
  it.each([
    { values: [3, 1, 2], middle: 2 },
    { values: [4, 1, 3, 2], middle: 2.5 },
    { values: [], middle: Number.NaN },
  ])('is $middle for $values', ({ values, middle }) => {
    expect(median(values)).toBe(middle);
  });
});

describe('the cost an analyzer adds of its own', () => {
  it('takes away every dependency once, however it is reached', () => {
    const analyzers = [
      { name: 'facts' },
      { name: 'lint', dependencies: ['facts'] },
      { name: 'review', dependencies: ['lint', 'facts'] },
    ];

    expect(ownCosts(analyzers, { facts: 2, lint: 5, review: 6 })).toEqual({
      facts: 2,
      lint: 3,
      review: 0,
    });
  });

  it('has no number for an analyzer or a dependency that was not timed', () => {
    const analyzers = [{ name: 'lint', dependencies: ['facts'] }, { name: 'other' }];

    expect(ownCosts(analyzers, { lint: 5 })).toEqual({ lint: Number.NaN, other: Number.NaN });
  });
});

describe('the weights', () => {
  it('scales to the heaviest analyzer and never drops to zero', () => {
    expect(weightsFromSeconds({ slow: 50, half: 25, tiny: 0.001 })).toEqual({
      slow: 100,
      half: 50,
      tiny: 1,
    });
  });

  it('blends the share each report gives an analyzer', () => {
    const reports = [{ costs: { lint: 3, test: 1 } }, { costs: { lint: 1, test: 1, rare: 0 } }];

    expect(blendReports(reports)).toEqual({ lint: 125, test: 75, rare: 1 });
  });
});
