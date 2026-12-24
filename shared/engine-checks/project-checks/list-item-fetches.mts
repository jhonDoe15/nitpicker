import { PROJECT_CHECK_RULE_IDS } from '../../project-rules/families/project-check-rules.mts';
import type { Finding } from '../../values/findings.mts';
import type { EngineHooks } from '../../engine/engine-run.mts';
import {
  engineRuleFindings,
  messageOf,
  type ProjectCheckRequest,
} from './engine-rule-findings.mts';

const STEP = {
  step: 'list-item-fetch',
  tool: 'structure',
  label: 'the check for list rows that fetch their own data',
  unchecked: 'List rows that send a request each',
};

const RENDERING = /\.[jt]sx$/u;

export function listItemFetchFindings(
  request: ProjectCheckRequest,
  hooks: EngineHooks = {},
): Finding[] {
  const files = request.files.filter((file) => RENDERING.test(file));
  const runs = [{ step: STEP, command: ['list-item-fetch'], files }];
  const ids = [PROJECT_CHECK_RULE_IDS.listItemFetch];
  return engineRuleFindings({ ...request, files }, { ids, subjectOf: messageOf, runs }, hooks);
}
