import { LAST_DAY_LEFT_OUT } from '../../../../catalog/rules/effects-rule-names.mts';
import { code } from '../text.mts';
import type { LeftOutDayFact } from '../message-facts.mts';

const HARMS: Readonly<Record<LeftOutDayFact['reason'], string>> = {
  picked:
    'the start of the last day, so whatever happened during that day is missing, and a range of one day finds nothing.',
  lastDay:
    'the start of the last day of the period, so whatever happened during that day is missing.',
  sameDay: 'the start of the same day at both ends, so it finds nothing.',
};

const OPEN_END = [
  'If the end is meant to be left out, compare with `<` (`LessThan`), or say so in its name (`toExclusive`).',
];

function lastDayLeftOut({ method, value, reason }: LeftOutDayFact): string {
  return [
    'End the range before the start of the next day: at or after `from.atStartOfDay()` and before',
    `${code('to.plusDays(1).atStartOfDay()')}. ${code(`${method}()`)} compares ${code(value)} with ${HARMS[reason]}`,
    '`LocalTime.MAX` is no safe end, because a driver or database that keeps fewer digits can round it up to the',
    'next day.',
    ...(reason === 'picked' ? OPEN_END : []),
  ].join(' ');
}

export const RANGE_MESSAGES = { [LAST_DAY_LEFT_OUT]: lastDayLeftOut };
