import {
  ENTITY_RELOADED_AFTER_BULK_UPDATE,
  OVERRIDE_DROPS_BASE_STATE,
  RETRY_WITH_STALE_OBJECT,
  STATIC_IO_ACCESS,
} from '../../../catalog/rules/effects-rule-names.mts';
import { callPath, code } from './text.mts';
import type {
  BaseStateFact,
  ReloadedFact,
  StaleRetryFact,
  StaticAccessFact,
} from './message-facts.mts';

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

function staticAccess({ method, holder, kind, path }: StaticAccessFact): string {
  return [
    `Inject what does this I/O instead of reaching it through ${code(holder)}:`,
    `${code(`${method}()`)} ${callPath(path)}, which reaches ${kind} I/O through a static field,`,
    'so no constructor shows the dependency and no test or configuration can replace it.',
  ].join(' ');
}

const APART = { callback: 'may run', apart: 'runs' };

function reloaded(fact: ReloadedFact): string {
  const { method, form, entity, property, query, first, again } = fact;
  const refresh = `${code('entityManager.refresh(entity)')} after it`;
  const remedy =
    form === 'shared'
      ? `Put ${code('clearAutomatically = true, flushAutomatically = true')} on the ${code('@Modifying')} of` +
        ` ${code(query)}, or call ${refresh}:`
      : `Load ${code(entity)} only after ${code(query)}, which ${APART[form]} in a transaction of its own,` +
        ` or call ${refresh}:`;
  return [
    `${remedy} ${code(`${method}()`)} loads ${code(entity)} with ${code(first)}, the query changes`,
    `${code(property)} in the database only, and ${code(again)} gives back the object loaded before,`,
    'with the old value.',
  ].join(' ');
}

export const STATE_MESSAGES = {
  [ENTITY_RELOADED_AFTER_BULK_UPDATE]: reloaded,
  [RETRY_WITH_STALE_OBJECT]: staleRetry,
  [OVERRIDE_DROPS_BASE_STATE]: baseState,
  [STATIC_IO_ACCESS]: staticAccess,
};
