import { describe, expect, it } from 'vitest';
import { conjunctionVerdict, disjunctionVerdict, numberSamples } from './constant-verdicts.mts';

const compared = (operator: string, value: number) => ({
  operator,
  constant: { kind: 'number', value },
});
const named = (operator: string, value: string) => ({
  operator,
  constant: { kind: 'string', value },
});
const letters = ['a', 'b', 'm', 'x', 'z'].map((value) => ({ kind: 'string', value }));

describe('two comparisons of one value against constants', () => {
  const loose = compared('<=', 5);
  const tight = compared('<', 3);
  const samples = numberSamples(3, 5);

  it('drops the looser side of a conjunction whichever comes first', () => {
    const expected = { verdict: 'implied', redundant: loose, deciding: tight };

    expect(conjunctionVerdict(samples, loose, tight)).toEqual(expected);
    expect(conjunctionVerdict(samples, tight, loose)).toEqual(expected);
  });

  it('drops the tighter side of a disjunction whichever comes first', () => {
    const expected = { verdict: 'covered', redundant: tight, deciding: loose };

    expect(disjunctionVerdict(samples, loose, tight)).toEqual(expected);
    expect(disjunctionVerdict(samples, tight, loose)).toEqual(expected);
  });

  it('orders strings by their characters', () => {
    const early = named('<', 'b');
    const late = named('<=', 'x');

    expect(conjunctionVerdict(letters, early, late)).toEqual({
      verdict: 'implied',
      redundant: late,
      deciding: early,
    });
    expect(conjunctionVerdict(letters, named('<', 'b'), named('>', 'x'))).toEqual({
      verdict: 'impossible',
    });
  });
});
