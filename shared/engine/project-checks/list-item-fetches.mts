import { LIST_FETCH_RULE_IDS } from '../../project-rules/families/list-fetch-rules.mts';
import type { Finding } from '../../values/findings.mts';
import { fieldOf, textOf } from '../../values/readers.mts';
import type { EngineHooks } from '../engine-run.mts';
import { engineRuleFindings, type ProjectCheckRequest } from './engine-rule-findings.mts';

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
  const ids = Object.values(LIST_FETCH_RULE_IDS);
  const subjectOf = (row: unknown): string => textOf(fieldOf(row, 'message'));
  return engineRuleFindings({ ...request, files }, { ids, subjectOf, runs }, hooks);
}
