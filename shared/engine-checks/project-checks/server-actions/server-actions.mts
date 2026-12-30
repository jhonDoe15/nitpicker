import { PROJECT_CHECK_RULE_IDS } from '../../../project-rules/families/project-check-rules.mts';
import { fieldOf, textOf } from '../../../values/readers.mts';
import {
  rulesCheck,
  type ProjectCheck,
  type ProjectCheckRequest,
} from '../engine-rule-findings.mts';

const STEP = {
  step: 'server-action-without-auth',
  tool: 'structure',
  label: 'the check for server actions that anyone can call',
  unchecked: 'Server actions that change a record without a sign-in check',
};

function actionOf(row: unknown): string {
  return textOf(fieldOf(fieldOf(row, 'data'), 'subject'));
}

/** The check for server actions without a sign-in check. */
export function serverActionCheck(request: ProjectCheckRequest): ProjectCheck {
  const runs = [{ step: STEP, command: ['server-action-without-auth'], files: request.files }];
  const ids = [PROJECT_CHECK_RULE_IDS.serverActionWithoutAuth];
  return rulesCheck(request, { ids, subjectOf: actionOf, runs });
}
