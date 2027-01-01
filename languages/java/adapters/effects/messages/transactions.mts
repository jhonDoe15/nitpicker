import {
  ASYNC_READ_BEFORE_COMMIT,
  CHECK_THEN_WRITE_WITHOUT_LOCK,
  LOST_UPDATE,
  NOT_FOUND_NEVER_THROWN,
  SWALLOWED_ROLLBACK,
} from '../../../catalog/rules/effects-rule-names.mts';
import { callPath, code } from './text.mts';
import type {
  CheckThenWriteFact,
  LostUpdateFact,
  NotFoundFact,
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

function notFoundNeverThrown({ method, repository }: NotFoundFact): string {
  return [
    'Load the row first with `findById(id).orElseThrow(...)` and delete what it gives, or ask `existsById(id)`:',
    `${code(`${method}()`)} answers a missing row in ${code('catch (EmptyResultDataAccessException e)')}, but`,
    `${code(`${repository}.deleteById()`)} does nothing when no row has the id (Spring Data JPA 3.0.2 and later,`,
    'Spring Data JDBC), so that answer is never given and the caller is told that it worked.',
  ].join(' ');
}

const SUM_OR_ROW_LOCK = [
  'Let the database do the sum in a `@Modifying` query (`set e.number = e.number - :amount`), or read the row with',
  '`@Lock(LockModeType.PESSIMISTIC_WRITE)` in the same transaction',
].join(' ');
const FIXES: Readonly<Record<LostUpdateFact['library'], string>> = {
  jpa: `${SUM_OR_ROW_LOCK}, or add a \`@Version\` column and try again when the save fails.`,
  jdbc: [
    'Let the database do the sum (`set number = number - ?`), or read the row with `for update` in the same',
    'transaction.',
  ].join(' '),
  mybatis: [
    'Let the database do the sum (`setSql("number = number - {0}", amount)`), or read the row with `for update` in the',
    'same transaction, or add a `@Version` column with the `OptimisticLockerInnerInterceptor` and check that',
    '`updateById` changed a row.',
  ].join(' '),
  mongodb: [
    'Let the database do the sum (`new Update().inc("number", amount)`), or add a `@Version` field and try again when',
    'the save fails.',
  ].join(' '),
};

type DetailedReason = 'defaultLevel' | 'level' | 'ownCall' | 'joined';
type DetailedFact = Extract<LostUpdateFact, { reason: DetailedReason }>;
type PlainFact = Exclude<LostUpdateFact, DetailedFact>;
const PLAIN_REASONS: Readonly<Record<PlainFact['reason'], string>> = {
  none: '',
  lateLock: 'The lock does not help, because the number was read before it. ',
  lockWithoutTransaction:
    'The lock does not help, because without a transaction it ends with its own query. ',
  queryIgnoresVersion:
    'The `@Version` column does not help, because an update query does not compare it. ',
  columnIgnoresVersion:
    'The `@Version` column does not help, because this column is excluded with `@OptimisticLock`. ',
  readAgainOnSave:
    '`@OptimisticLocking` does not help, because `save` reads the row again outside a transaction. ',
  limitOnly: 'The condition only checks the limit, and the old number can pass it twice. ',
};

const VERSION_IS_NO_HELP: ReadonlySet<LostUpdateFact['reason']> = new Set([
  'queryIgnoresVersion',
  'columnIgnoresVersion',
  'readAgainOnSave',
]);

function isPlain(fact: LostUpdateFact): fact is PlainFact {
  return Object.hasOwn(PLAIN_REASONS, fact.reason);
}

function reasonOf(fact: LostUpdateFact): string {
  if (isPlain(fact)) {
    return PLAIN_REASONS[fact.reason];
  }
  switch (fact.reason) {
    case 'defaultLevel':
      return `At its default isolation level, a ${fact.database} transaction does not prevent this. `;
    case 'level':
      return `A transaction with ${code(fact.level)} does not prevent this on ${fact.database}. `;
    case 'ownCall':
      return `${code(fact.level)} has no effect, because a call from the same class skips the transaction proxy. `;
    case 'joined':
      return [
        `${code(fact.level)} has no effect, because the method joins the transaction of`,
        `${code(`${fact.outer}()`)}. `,
      ].join(' ');
  }
}

function lostUpdate(fact: LostUpdateFact): string {
  const { method, value, library, reason } = fact;
  const fix = VERSION_IS_NO_HELP.has(reason) ? `${SUM_OR_ROW_LOCK}.` : FIXES[library];
  return [
    `Two requests at once lose one change of ${code(value)}: ${code(`${method}()`)} reads the number, changes it in`,
    `the code and writes it back, over what the other request wrote. ${reasonOf(fact)}${fix}`,
  ].join(' ');
}

export const TRANSACTION_MESSAGES = {
  [ASYNC_READ_BEFORE_COMMIT]: uncommittedRow,
  [CHECK_THEN_WRITE_WITHOUT_LOCK]: checkThenWrite,
  [LOST_UPDATE]: lostUpdate,
  [NOT_FOUND_NEVER_THROWN]: notFoundNeverThrown,
  [SWALLOWED_ROLLBACK]: swallowedRollback,
};
