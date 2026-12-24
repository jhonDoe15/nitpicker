import { describe, expect, it } from 'vitest';
import { rankingLines } from './ranking-lines.mts';

describe('structure ranking lines', () => {
  it('prints the ten largest entries of a ranking with the metric it ranks by', () => {
    const entries = Array.from({ length: 11 }, (_, index) => ({
      source: 'a.ts',
      start: index + 1,
      function: `f${String(index)}`,
      lines: 30,
    }));

    expect(rankingLines({ functionLines: entries })).toEqual([
      '\nfunctionLines:',
      ...entries
        .slice(0, 10)
        .map(({ start, function: name }) => `30\ta.ts:${String(start)}\t${name}`),
    ]);
  });

  it('names a class entry by its class and leaves an unknown ranking without a metric', () => {
    const entry = { source: 'b.ts', start: 2, class: 'Order', members: 4 };

    expect(rankingLines({ classMembers: [entry], other: [entry] })).toEqual([
      '\nclassMembers:',
      '4\tb.ts:2\tOrder',
      '\nother:',
      'undefined\tb.ts:2\tOrder',
    ]);
  });
});
