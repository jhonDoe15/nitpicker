import { describe, expect, it } from 'vitest';
import { EFFECTS_MESSAGES } from '../../effects-messages.mts';

const fix = [
  'End the range before the start of the next day: at or after `from.atStartOfDay()` and before',
  '`to.plusDays(1).atStartOfDay()`.',
].join(' ');
const unsafe = [
  '`LocalTime.MAX` is no safe end, because a driver or database that keeps fewer digits can round it up to the',
  'next day.',
].join(' ');
const open =
  ' If the end is meant to be left out, compare with `<` (`LessThan`), or say so in its name (`toExclusive`).';
const found = { method: 'Reports.paid', value: 'Payment.paidAt' } as const;

describe('the message of the rule for last days that are left out', () => {
  it.each([
    [
      'picked',
      'the start of the last day, so whatever happened during that day is missing, and a range of one day finds nothing.',
      open,
    ],
    [
      'lastDay',
      'the start of the last day of the period, so whatever happened during that day is missing.',
      '',
    ],
    ['sameDay', 'the start of the same day at both ends, so it finds nothing.', ''],
  ] as const)('leads with the fix and names the harm: %s', (reason, harm, advice) => {
    const message = EFFECTS_MESSAGES.LastDayLeftOut({ ...found, reason });

    expect(message).toBe(
      `${fix} \`Reports.paid()\` compares \`Payment.paidAt\` with ${harm} ${unsafe}${advice}`,
    );
  });
});
