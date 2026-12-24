import { PROJECT_CHECK_RULE_IDS } from '../../project-rules/families/project-check-rules.mts';
import type { Finding } from '../../values/findings.mts';
import type { EngineHooks } from '../../engine/engine-run.mts';
import { singleRuleFindings, type ProjectCheckRequest } from './engine-rule-findings.mts';

const CHECK = {
  rule: PROJECT_CHECK_RULE_IDS.undefinedClientEnv,
  label: 'the check for environment variables that browser code cannot read',
  unchecked: 'Environment variables that are undefined in the browser',
};

export function clientEnvFindings(
  request: ProjectCheckRequest,
  hooks: EngineHooks = {},
): Finding[] {
  return singleRuleFindings(request, CHECK, hooks);
}
