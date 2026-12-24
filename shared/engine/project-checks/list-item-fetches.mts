import { LIST_FETCH_RULE_IDS } from '../../project-rules/families/list-fetch-rules.mts';
import type { Finding } from '../../values/findings.mts';
import { fieldOf, textOf } from '../../values/readers.mts';
import type { EngineHooks } from '../engine-run.mts';
import {
  engineRuleFindings,
  type ProjectCheck,
  type ProjectCheckRequest,
} from './engine-rule-findings.mts';

const CHECK: ProjectCheck = {
  command: 'list-item-fetch',
  ids: Object.values(LIST_FETCH_RULE_IDS),
  label: 'the check for list rows that fetch their own data',
  unchecked: 'List rows that send a request each',
  subjectOf: (row) => textOf(fieldOf(row, 'message')),
};

const RENDERING = /\.[jt]sx$/u;

export function listItemFetchFindings(
  request: ProjectCheckRequest,
  hooks: EngineHooks = {},
): Finding[] {
  const files = request.files.filter((file) => RENDERING.test(file));
  return engineRuleFindings(CHECK, { ...request, files }, hooks);
}
