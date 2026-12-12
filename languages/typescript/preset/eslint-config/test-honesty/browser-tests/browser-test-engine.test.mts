import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import {
  browserTestSettings,
  ENGINE_BROWSER_TEST_RULES,
  isBrowserTestRuleOnEngine,
} from './browser-test-engine.mts';
import { browserTestRuleIds } from './browser-test-rules.mts';

const CYPRESS_RULE = 'cypress/no-pause';
const PLAYWRIGHT_RULE = 'playwright/no-page-pause';

describe('the browser test rules on the engine', () => {
  it('knows the rules the engine has, which are the rules the preset enables', () => {
    const source = readFileSync(
      new URL(
        '../../../../../../engine/src/typescript/rules/browser_tests/mod.rs',
        import.meta.url,
      ),
      'utf8',
    );
    const listed = /pub const RULES: \[&str; \d+\] = \[([^\]]*)\]/u.exec(source)?.[1] ?? '';
    const engineRules = [...listed.matchAll(/"([^"]+)"/gu)].map(([, name]) => name ?? '');

    expect([...ENGINE_BROWSER_TEST_RULES]).toEqual(engineRules);
    expect([...ENGINE_BROWSER_TEST_RULES].toSorted()).toEqual(browserTestRuleIds.toSorted());
  });

  it('leaves a rule given options to the plugin', () => {
    expect(isBrowserTestRuleOnEngine([CYPRESS_RULE, 'error'])).toBe(true);
    expect(isBrowserTestRuleOnEngine([PLAYWRIGHT_RULE, ['error']])).toBe(true);
    expect(
      isBrowserTestRuleOnEngine([
        'playwright/missing-playwright-await',
        ['error', { customMatchers: ['toBeShown'] }],
      ]),
    ).toBe(false);
    expect(isBrowserTestRuleOnEngine(['playwright/no-nth-methods', 'error'])).toBe(false);
  });

  it('tells the engine when the group declares cy a global', () => {
    const rules = { [CYPRESS_RULE]: 'error' };
    const chosen = new Set([CYPRESS_RULE]);

    expect(browserTestSettings({ rules, globals: { cy: 'readonly' } }, chosen)).toEqual([
      'cypress/declared-cy=1',
    ]);
    expect(browserTestSettings({ rules, globals: { cy: 'off' } }, chosen)).toEqual([]);
    expect(browserTestSettings({ rules }, chosen)).toEqual([]);
    expect(browserTestSettings({ rules, globals: { cy: 'readonly' } }, new Set())).toEqual([]);
  });
});
