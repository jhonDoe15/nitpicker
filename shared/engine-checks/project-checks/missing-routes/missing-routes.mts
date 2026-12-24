import { PROJECT_CHECK_RULE_IDS } from '../../../project-rules/families/project-check-rules.mts';
import type { Finding } from '../../../values/findings.mts';
import { fieldOf, textOf } from '../../../values/readers.mts';
import type { EngineHooks } from '../../../engine/engine-run.mts';
import { engineRuleFindings, type ProjectCheckRequest } from '../engine-rule-findings.mts';

const STEP = {
  step: 'request-without-route',
  tool: 'structure',
  label: 'the check for requests that no route answers',
  unchecked: 'Requests to a route that does not exist or refuses the method',
};

function requestOf(row: unknown): string {
  return textOf(fieldOf(fieldOf(row, 'data'), 'subject'));
}

export function missingRouteFindings(
  request: ProjectCheckRequest,
  hooks: EngineHooks = {},
): Finding[] {
  const runs = [{ step: STEP, command: ['request-without-route'], files: request.files }];
  const ids = [PROJECT_CHECK_RULE_IDS.requestWithoutRoute];
  return engineRuleFindings(request, { ids, subjectOf: requestOf, runs }, hooks);
}
