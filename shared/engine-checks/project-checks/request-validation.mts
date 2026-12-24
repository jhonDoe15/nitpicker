import { PROJECT_CHECK_RULE_IDS } from '../../project-rules/families/project-check-rules.mts';
import type { Finding } from '../../values/findings.mts';
import type { EngineHooks } from '../../engine/engine-run.mts';
import { singleRuleFindings, type ProjectCheckRequest } from './engine-rule-findings.mts';

const CHECK = {
  rule: PROJECT_CHECK_RULE_IDS.skippedRequestValidation,
  label: 'the check for validation rules that never run',
  unchecked: 'Validation rules on request classes that never run',
};

export function requestValidationFindings(
  request: ProjectCheckRequest,
  hooks: EngineHooks = {},
): Finding[] {
  return singleRuleFindings(request, CHECK, hooks);
}
