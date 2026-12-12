import { fieldOf } from '../../../../../../shared/values/readers.mts';

type Group = { readonly rules: Readonly<Record<string, unknown>>; readonly globals?: unknown };

export const ENGINE_BROWSER_TEST_RULES: ReadonlySet<string> = new Set([
  'cypress/no-assigning-return-values',
  'cypress/no-async-tests',
  'cypress/no-pause',
  'playwright/missing-playwright-await',
  'playwright/no-element-handle',
  'playwright/no-networkidle',
  'playwright/no-page-pause',
  'playwright/prefer-web-first-assertions',
]);

const CYPRESS_GLOBAL = 'cy';
const DECLARED_CY = 'cypress/declared-cy=1';

/** A browser-test rule the engine runs: one the preset enables, given no options. */
export function isBrowserTestRuleOnEngine([ruleId, setting]: readonly [string, unknown]): boolean {
  return ENGINE_BROWSER_TEST_RULES.has(ruleId) && (!Array.isArray(setting) || setting.length <= 1);
}

/**
 * The setting that tells the engine the group declares `cy` as a global: the scope manager then resolves `cy`, and
 * the preset's Cypress gate, which looks for `cy` among the names left to the global scope, does not open.
 */
export function browserTestSettings(group: Group, chosen: ReadonlySet<string>): string[] {
  const cypress = Object.keys(group.rules).some(
    (ruleId) => ruleId.startsWith('cypress/') && chosen.has(ruleId),
  );
  const declared = fieldOf(group.globals, CYPRESS_GLOBAL);
  return cypress && declared !== undefined && declared !== 'off' ? [DECLARED_CY] : [];
}
