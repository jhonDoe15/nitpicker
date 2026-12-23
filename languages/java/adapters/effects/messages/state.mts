import {
  OVERRIDE_DROPS_BASE_STATE,
  RETRY_WITH_STALE_OBJECT,
} from '../../../catalog/rules/effects-rule-names.mts';
import { code } from './text.mts';
import type { BaseStateFact, StaleRetryFact } from './message-facts.mts';

function staleRetry({ method, scope, object, write }: StaleRetryFact): string {
  const where =
    scope === '@Retryable'
      ? 'is retried by `@Retryable` after an optimistic-lock conflict but takes the object to save as a parameter'
      : `retries after an optimistic-lock conflict (${scope}) but sends an object that was read or built outside` +
        ' the retry';
  return [
    'Re-read the row by id and re-apply the change inside the retried scope',
    '(`Mono.defer { findById(id).map(change).flatMap(save) }`, a loop that loads the row on each attempt,',
    `or a \`@Retryable\` method that takes the id): ${code(`${method}()`)} ${where},`,
    `then calls ${code(write)} with ${code(object)}, which keeps the old version,`,
    'so every attempt fails the same way.',
  ].join(' ');
}

function baseState({ method, field, reader }: BaseStateFact): string {
  return [
    `Keep ${code(field)} of the base class correct: call the \`super\` method too, or override ${code(`${reader}()`)}`,
    `so it answers from where this override puts the work. ${code(`${method}()`)} moves the work of the method it`,
    `overrides elsewhere, so ${code(field)} misses its update,`,
    `and the inherited ${code(`${reader}()`)} still reads it.`,
  ].join(' ');
}

export const STATE_MESSAGES = {
  [RETRY_WITH_STALE_OBJECT]: staleRetry,
  [OVERRIDE_DROPS_BASE_STATE]: baseState,
};
