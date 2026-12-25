import {
  ASYNC_READ_BEFORE_COMMIT,
  CHECK_THEN_WRITE_WITHOUT_LOCK,
  SWALLOWED_ROLLBACK,
} from '../../../catalog/rules/effects-rule-names.mts';
import { callPath, code } from './text.mts';
import type {
  CheckThenWriteFact,
  SwallowedRollbackFact,
  UncommittedRowFact,
} from './message-facts.mts';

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

function swallowedRollback(fact: SwallowedRollbackFact): string {
  const { method, scope, transaction, path, caught } = fact;
  return [
    'Throw this failure on, or keep it out of the transaction:',
    `${code(`${method}()`)} ${callPath(path)} inside the transaction of ${code(`${transaction}()`)} (${scope}),`,
    `catches its ${code(caught)} and goes on. The failure has already marked that transaction for rollback, so the`,
    'commit fails and everything in it is lost. To go on after a failure, run each call in a transaction of its own:',
    'drop the outer transaction when the called method opens one, or make the call in a `TransactionTemplate` with',
    '`REQUIRES_NEW`. For a business exception thrown before any write, `noRollbackFor` on the called method is enough.',
  ].join(' ');
}

export const TRANSACTION_MESSAGES = {
  [ASYNC_READ_BEFORE_COMMIT]: uncommittedRow,
  [CHECK_THEN_WRITE_WITHOUT_LOCK]: checkThenWrite,
  [SWALLOWED_ROLLBACK]: swallowedRollback,
};
