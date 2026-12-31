import { textOf } from '../../../../../shared/values/readers.mts';
import { PRECONDITION_MESSAGE_RULE } from '../../../catalog/rules/review-rule-names.mts';
import type { MinedRule } from '../review-types.mts';

export const PRECONDITION_MESSAGE_EXCEPTION_RULE = `pmd/${PRECONDITION_MESSAGE_RULE}`;

function messageFor({ checked, named }: { checked: string; named: string }): string {
  return (
    `The check is on \`${checked}\` but its message names \`${named}\`, so a failure points at the wrong value. ` +
    `Check \`${named}\`, or change the message to name \`${checked}\`.`
  );
}

export const preconditionMessageRule: MinedRule = {
  id: PRECONDITION_MESSAGE_RULE,
  message: (data) => messageFor({ checked: textOf(data['key']), named: textOf(data['name']) }),
};

export const PRECONDITION_MESSAGE_ALLOWED = messageFor({ checked: '<value>', named: '<name>' });
