import { SWALLOWED_ROLLBACK } from '../../../catalog/rules/effects-rule-names.mts';
import { callPath, code } from './text.mts';
import type { SwallowedRollbackFact } from './message-facts.mts';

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

export const ROLLBACK_MESSAGES = {
  [SWALLOWED_ROLLBACK]: swallowedRollback,
};
