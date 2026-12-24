import { PROJECT_CHECK_RULE_IDS } from '../../project-rules/families/project-check-rules.mts';
import type { Finding } from '../../values/findings.mts';
import type { EngineHooks } from '../../engine/engine-run.mts';
import { singleRuleFindings, type ProjectCheckRequest } from './engine-rule-findings.mts';

const CHECK = {
  rule: PROJECT_CHECK_RULE_IDS.listItemFetch,
  label: 'the check for list rows that fetch their own data',
  unchecked: 'List rows that send a request each',
};

const RENDERING = /\.[jt]sx$/u;

export function listItemFetchFindings(
  request: ProjectCheckRequest,
  hooks: EngineHooks = {},
): Finding[] {
  const files = request.files.filter((file) => RENDERING.test(file));
  return singleRuleFindings({ ...request, files }, CHECK, hooks);
}
