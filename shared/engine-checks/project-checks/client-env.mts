import { PROJECT_CHECK_RULE_IDS } from '../../project-rules/families/project-check-rules.mts';
import type { Finding } from '../../values/findings.mts';
import type { EngineHooks } from '../../engine/engine-run.mts';
import {
  engineRuleFindings,
  messageOf,
  type ProjectCheckRequest,
} from './engine-rule-findings.mts';

const STEP = {
  step: 'undefined-client-env',
  tool: 'structure',
  label: 'the check for environment variables that browser code cannot read',
  unchecked: 'Environment variables that are undefined in the browser',
};

export function clientEnvFindings(
  request: ProjectCheckRequest,
  hooks: EngineHooks = {},
): Finding[] {
  const runs = [{ step: STEP, command: ['undefined-client-env'], files: request.files }];
  const ids = [PROJECT_CHECK_RULE_IDS.undefinedClientEnv];
  return engineRuleFindings(request, { ids, subjectOf: messageOf, runs }, hooks);
}
