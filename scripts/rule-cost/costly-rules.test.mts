import { describe, expect, it } from 'vitest';
import {
  costReport,
  evenSample,
  ruleCosts,
  ruleTimes,
  sampleCount,
  unexpectedCosts,
} from './costly-rules.mts';

function passOf(rules: Readonly<Record<string, number>>) {
  return {
    stats: {
      times: {
        passes: [
          {
            rules: Object.fromEntries(
              Object.entries(rules).map(([rule, total]) => [rule, { total }]),
            ),
          },
        ],
      },
    },
  };
}

describe('the cost of each lint rule', () => {
  it('adds the time of a rule over every file and pass', () => {
    expect(ruleTimes([passOf({ a: 1, b: 2 }), passOf({ a: 3 }), {}])).toEqual([
      { rule: 'a', ms: 4 },
      { rule: 'b', ms: 2 },
    ]);
  });

  it('lists the slowest rule first and marks a rule that takes over fifteen times the mean', () => {
    const cheap = Array.from({ length: 19 }, (_, index) => ({ rule: `r${String(index)}`, ms: 0 }));
    const costs = ruleCosts([...cheap, { rule: 'slow', ms: 400 }]);

    expect([costs[0], costs[1], unexpectedCosts(costs, new Set()).map(({ rule }) => rule)]).toEqual(
      [
        { rule: 'slow', ms: 400, timesMean: 20, costly: true },
        { rule: 'r0', ms: 0, timesMean: 0, costly: false },
        ['slow'],
      ],
    );
    expect(unexpectedCosts(costs, new Set(['slow']))).toEqual([]);
    expect(ruleCosts([])).toEqual([]);
  });

  it('samples evenly over the whole list', () => {
    const items = Array.from({ length: 10 }, (_, index) => index);

    expect([evenSample(items, 4), evenSample(items, 20), evenSample([], 3)]).toEqual([
      [0, 2, 5, 7],
      items,
      [],
    ]);
  });
});

describe('what rules:cost prints', () => {
  it('samples 400 files by default or the count asked for', () => {
    expect([sampleCount(undefined), sampleCount('25')]).toEqual([400, 25]);
  });

  it.each(['0', '2.5', 'many'])('rejects %s as the number of files to sample', (requested) => {
    expect(() => sampleCount(requested)).toThrow(
      new Error(`The number of files to sample must be a positive whole number, not ${requested}`),
    );
  });

  it('lists the rule times and passes when only known costly rules are slow', () => {
    const known = {
      rule: 'nitpicker/no-decided-condition',
      ms: 300.4,
      timesMean: 20,
      costly: true,
    };
    const cheap = { rule: 'nitpicker/cheap', ms: 2, timesMean: 0.1, costly: false };

    expect(costReport([known, cheap], 3, 1234.6)).toEqual({
      text: [
        'Rule time over 3 files, 2 rules; x = times the mean rule:',
        'Type program build and type check of the 3 sampled files: 1235 ms (not in the rule times).',
        '     300 ms    20.0x  nitpicker/no-decided-condition  (costly: asks the solver about each condition)',
        '       2 ms     0.1x  nitpicker/cheap',
        'No rule outside the known costly ones takes fifteen times the mean.',
        '',
      ].join('\n'),
      exitCode: 0,
    });
  });

  it('fails and names a slow rule that is not known to be costly', () => {
    const slow = { rule: 'nitpicker/slow', ms: 900, timesMean: 16, costly: true };

    expect(costReport([slow], 1, 0)).toEqual({
      text: [
        'Rule time over 1 files, 1 rules; x = times the mean rule:',
        'Type program build and type check of the 1 sampled files: 0 ms (not in the rule times).',
        '     900 ms    16.0x  nitpicker/slow  (costly: not expected)',
        'Fifteen times the mean or more: nitpicker/slow. Make the rule cheaper, or add it to ' +
          'KNOWN_COSTLY in scripts/rule-cost/costly-rules.mts with the reason in the pull request.',
        '',
      ].join('\n'),
      exitCode: 1,
    });
  });
});

describe('timings with gaps', () => {
  it('counts a pass without rules and a rule without a total as no time', () => {
    const result = { stats: { times: { passes: [{}, { rules: { a: {} } }] } } };

    expect(ruleTimes([result])).toEqual([{ rule: 'a', ms: 0 }]);
  });

  it('calls no rule costly when none took any time', () => {
    expect(ruleCosts([{ rule: 'a', ms: 0 }])).toEqual([
      { rule: 'a', ms: 0, timesMean: 0, costly: false },
    ]);
  });
});
