import { CHECK_THEN_WRITE_WITHOUT_LOCK } from '../../../catalog/rules/effects-rule-names.mts';
import { code } from './text.mts';
import type { CheckThenWriteFact } from './message-facts.mts';

function checkThenWrite({ method, read, write }: CheckThenWriteFact): string {
  return [
    'Make the check and the write one atomic step: read with `@Lock(LockModeType.PESSIMISTIC_WRITE)` inside a',
    'transaction, add a `@Version` column to the entity, use an upsert, or back the check with a unique',
    `constraint: ${code(`${method}()`)} reads with ${code(read)} and then decides a write with ${code(write)},`,
    'so two concurrent callers can both pass the check.',
  ].join(' ');
}

export const RACE_MESSAGES = {
  [CHECK_THEN_WRITE_WITHOUT_LOCK]: checkThenWrite,
};
