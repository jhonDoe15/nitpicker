import { STATED_RULE_IDS } from '../../project-rules/families/stated-rules.mts';
import type { Finding } from '../../values/findings.mts';
import { fieldOf, textOf } from '../../values/readers.mts';
import type { EngineHooks } from '../engine-run.mts';
import {
  engineRuleFindings,
  type ProjectCheck,
  type ProjectCheckRequest,
} from '../project-checks/engine-rule-findings.mts';

const CHECK: ProjectCheck = {
  command: 'stated-values',
  ids: Object.values(STATED_RULE_IDS),
  label: 'the check for repeated formats, restated lists and second libraries',
  unchecked: 'Regexes written in several files, lists written out twice and second libraries',
  subjectOf: (row) => textOf(fieldOf(fieldOf(row, 'data'), 'subject')),
};

export type StatedValuesRequest = ProjectCheckRequest;

export function statedValueFindings(
  request: StatedValuesRequest,
  hooks: EngineHooks = {},
): Finding[] {
  return engineRuleFindings(CHECK, request, hooks);
}
