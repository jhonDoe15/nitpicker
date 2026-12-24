import { PROJECT_CHECK_RULE_IDS } from '../../../project-rules/families/project-check-rules.mts';
import type { Finding } from '../../../values/findings.mts';
import { fieldOf, textOf } from '../../../values/readers.mts';
import type { EngineHooks } from '../../../engine/engine-run.mts';
import { engineRuleFindings, type ProjectCheckRequest } from '../engine-rule-findings.mts';

const STEP = {
  step: 'server-action-without-auth',
  tool: 'structure',
  label: 'the check for server actions that anyone can call',
  unchecked: 'Server actions that change a record without a sign-in check',
};

function actionOf(row: unknown): string {
  return textOf(fieldOf(fieldOf(row, 'data'), 'subject'));
}

export function serverActionFindings(
  request: ProjectCheckRequest,
  hooks: EngineHooks = {},
): Finding[] {
  const runs = [{ step: STEP, command: ['server-action-without-auth'], files: request.files }];
  const ids = [PROJECT_CHECK_RULE_IDS.serverActionWithoutAuth];
  return engineRuleFindings(request, { ids, subjectOf: actionOf, runs }, hooks);
}
