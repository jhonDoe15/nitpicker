import {
  ASYNC_READ_BEFORE_COMMIT,
  CHECK_THEN_WRITE_WITHOUT_LOCK,
} from '../../../catalog/rules/effects-rule-names.mts';
import { callPath, code } from './text.mts';
import type { CheckThenWriteFact, UncommittedRowFact } from './message-facts.mts';

function checkThenWrite({ method, read, write }: CheckThenWriteFact): string {
  return [
    'Make the check and the write one atomic step: read with `@Lock(LockModeType.PESSIMISTIC_WRITE)` inside a',
    'transaction, add a `@Version` column to the entity, use an upsert, or back the check with a unique',
    `constraint: ${code(`${method}()`)} reads with ${code(read)} and then decides a write with ${code(write)},`,
    'so two concurrent callers can both pass the check.',
  ].join(' ');
}

function uncommittedRow({ method, scope, entity, write, path }: UncommittedRowFact): string {
  return [
    'Start this work after the commit: publish an event that a `@TransactionalEventListener` handles, or register it',
    `with ${code('TransactionSynchronization.afterCommit()')}. ${code(`${method}()`)} adds a new ${code(entity)} with`,
    `${code(write)} in a transaction (${scope}) and, before it commits, ${callPath(path)} on another thread,`,
    'which fails or finds nothing when it runs first.',
  ].join(' ');
}

export const RACE_MESSAGES = {
  [ASYNC_READ_BEFORE_COMMIT]: uncommittedRow,
  [CHECK_THEN_WRITE_WITHOUT_LOCK]: checkThenWrite,
};
