import { parseJson, textsOf } from '../../../../shared/values/readers.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';

export const SELECTED_RULES_VARIABLE = 'NITPICKER_FIX_SELECTED_ESLINT_RULES';

export function selectedRulesValue(ruleIds: readonly string[]): string {
  return JSON.stringify(ruleIds);
}

export function selectedRulesOf(environment: Environment): readonly string[] {
  const value = environment[SELECTED_RULES_VARIABLE];
  return value === undefined ? [] : textsOf(parseJson(value));
}
