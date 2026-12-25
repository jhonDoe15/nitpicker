import { describe, expect, it } from 'vitest';
import { EFFECTS_TOOL, noticesOf } from './effects-notices.mts';
import { reportOf } from './effects-types.mts';

describe('noticesOf', () => {
  it.each([
    [{ oversizedMethods: 2, timeBudgetExceeded: false }, '2 methods too large to analyze'],
    [{ oversizedMethods: 0, timeBudgetExceeded: true }, 'the time budget ran out'],
  ])('names only what cut the analysis short: %j', (degraded, reason) => {
    expect(noticesOf(reportOf({ degraded }))).toEqual([
      {
        tool: EFFECTS_TOOL,
        rule: 'effects-degraded',
        path: '.',
        identity: 'effects-degraded',
        message: [
          `The effects engine skipped part of this module (${reason}), so its rules did not check that code;`,
          'split the large methods, or set the effects option timeBudgetSeconds higher.',
        ].join(' '),
        classification: 'descriptive',
      },
    ]);
  });
});
