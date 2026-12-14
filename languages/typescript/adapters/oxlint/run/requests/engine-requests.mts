import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { checkoutModuleUrl } from '../../../../../../shared/paths/checkout-module.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import type { PlanGroup } from '../../plan/oxlint-shapes.mts';
import type { NodeReplay } from '../replay/node-replay.mts';

export type EngineRequests = {
  readonly engineRuleName: (ruleId: string) => string;
  readonly engineSettings: (request: {
    readonly rules: Readonly<Record<string, unknown>>;
    readonly filename: string;
    readonly chosen: ReadonlySet<string>;
    readonly project: { readonly root: string; readonly environment: Environment };
  }) => string[];
  readonly runsOnEngine: (entry: readonly [string, unknown]) => boolean;
  readonly isTypedOnEngine: (ruleId: string) => boolean;
  readonly isTestingLibraryRuleOnEngine: (ruleId: string) => boolean;
  readonly isReactXRuleOnEngine: (ruleId: string) => boolean;
  readonly conditionsHold: NodeReplay['conditionsHold'];
  readonly isRegexpRuleOnEngine: (entry: readonly [string, unknown]) => boolean;
  readonly isFunctionalRuleOnEngine: (entry: readonly [string, unknown]) => boolean;
  readonly regexpSettings: (group: PlanGroup, chosen: ReadonlySet<string>) => string[];
  readonly isJsxA11yRuleOnEngine: (entry: readonly [string, unknown], settings: unknown) => boolean;
  readonly vitestRulesOnEngine: (groups: readonly PlanGroup[]) => string[];
  readonly vitestSettings: (group: PlanGroup, chosen: ReadonlySet<string>) => string[];
  readonly jestRulesOnEngine: (groups: readonly PlanGroup[]) => string[];
  readonly jestSettings: (group: PlanGroup, chosen: ReadonlySet<string>) => string[];
  readonly formatjsRulesOnEngine: (groups: readonly PlanGroup[]) => string[];
  readonly formatjsSettings: (group: PlanGroup, chosen: ReadonlySet<string>) => string[];
  readonly isBrowserTestRuleOnEngine: (entry: readonly [string, unknown]) => boolean;
  readonly browserTestSettings: (group: PlanGroup, chosen: ReadonlySet<string>) => string[];
};

const REQUESTS_MODULE = '../../../../preset/eslint-plugin/engine/engine-requests.mjs';

function isEngineRequests(value: unknown): value is EngineRequests {
  return [
    'engineRuleName',
    'engineSettings',
    'runsOnEngine',
    'isTypedOnEngine',
    'isTestingLibraryRuleOnEngine',
    'isReactXRuleOnEngine',
    'conditionsHold',
    'isRegexpRuleOnEngine',
    'isFunctionalRuleOnEngine',
    'regexpSettings',
    'isJsxA11yRuleOnEngine',
    'vitestRulesOnEngine',
    'vitestSettings',
    'jestRulesOnEngine',
    'jestSettings',
    'formatjsRulesOnEngine',
    'formatjsSettings',
    'isBrowserTestRuleOnEngine',
    'browserTestSettings',
  ].every((name) => typeof fieldOf(value, name) === 'function');
}

export function importEngineRequests(): Promise<unknown> {
  return import(checkoutModuleUrl(new URL(REQUESTS_MODULE, import.meta.url)).href);
}

export async function engineRequests(load: () => Promise<unknown>): Promise<EngineRequests> {
  const loaded = await load();
  if (!isEngineRequests(loaded)) {
    throw new Error(`${REQUESTS_MODULE} does not export the engine requests`);
  }
  return loaded;
}

type OnEngine = (entry: readonly [string, unknown]) => boolean;

/** The rules of a plugin that every group gives in a form the engine runs: the engine runs those, the plugin
 * the rest. */
function namespaceRulesOnEngine(
  groups: readonly PlanGroup[],
  prefix: string,
  isOnEngine: OnEngine,
): string[] {
  const entries = groups.flatMap((group) => Object.entries(group.rules));
  const named = entries.filter(([ruleId]) => ruleId.startsWith(prefix));
  const javascript = new Set(named.filter((entry) => !isOnEngine(entry)).map(([ruleId]) => ruleId));
  return [...new Set(named.map(([ruleId]) => ruleId))].filter((id) => !javascript.has(id));
}

/** The regexp rules every group gives in a form the engine runs. */
export function regexpRulesOnEngine(
  groups: readonly PlanGroup[],
  { isRegexpRuleOnEngine }: EngineRequests,
): string[] {
  return namespaceRulesOnEngine(groups, 'regexp/', isRegexpRuleOnEngine);
}

const IMMUTABILITY_SETTING = 'immutability';
const TYPE_RATING_RULES: ReadonlySet<string> = new Set(['functional/prefer-immutable-types']);

/** The functional rules every group gives in a form the engine runs. The engine rates types with the default
 * overrides only, so a group with immutability settings keeps the rules that rate types with the plugin. */
export function functionalRulesOnEngine(
  groups: readonly PlanGroup[],
  { isFunctionalRuleOnEngine }: Pick<EngineRequests, 'isFunctionalRuleOnEngine'>,
): string[] {
  const onEngine = namespaceRulesOnEngine(groups, 'functional/', isFunctionalRuleOnEngine);
  const tuned = groups.some((group) => fieldOf(group.settings, IMMUTABILITY_SETTING) !== undefined);
  return tuned ? onEngine.filter((ruleId) => !TYPE_RATING_RULES.has(ruleId)) : onEngine;
}

/** The jsx-a11y rules the engine runs in every group that gives them: the preset's options, no plugin settings. */
export function jsxA11yRulesOnEngine(
  groups: readonly PlanGroup[],
  { isJsxA11yRuleOnEngine }: EngineRequests,
): string[] {
  const entries = groups.flatMap((group) =>
    Object.entries(group.rules)
      .filter(([ruleId]) => ruleId.startsWith('jsx-a11y/'))
      .map((entry) => ({
        ruleId: entry[0],
        onEngine: isJsxA11yRuleOnEngine(entry, group.settings),
      })),
  );
  const javascript = new Set(
    entries.filter(({ onEngine }) => !onEngine).map(({ ruleId }) => ruleId),
  );
  return [...new Set(entries.map(({ ruleId }) => ruleId))].filter((id) => !javascript.has(id));
}

const BROWSER_TEST_NAMESPACES = ['cypress/', 'playwright/'];
const PLAYWRIGHT_SETTINGS = 'playwright';

function isBrowserTestRule(ruleId: string): boolean {
  return BROWSER_TEST_NAMESPACES.some((namespace) => ruleId.startsWith(namespace));
}

/**
 * The Cypress and Playwright rules the engine runs for every group that enables them: a group that gives a rule
 * options, or gives the Playwright plugin settings (aliases, messages), leaves that rule to the plugin everywhere.
 */
export function browserTestRulesOnEngine(
  groups: readonly PlanGroup[],
  { isBrowserTestRuleOnEngine }: EngineRequests,
): string[] {
  const entries = groups.flatMap((group) =>
    Object.entries(group.rules)
      .filter(([ruleId]) => isBrowserTestRule(ruleId))
      .map((entry) => ({ group, entry })),
  );
  const javascript = new Set(
    entries
      .filter(
        ({ group, entry }) =>
          !isBrowserTestRuleOnEngine(entry) ||
          (entry[0].startsWith('playwright/') &&
            fieldOf(group.settings, PLAYWRIGHT_SETTINGS) !== undefined),
      )
      .map(({ entry: [ruleId] }) => ruleId),
  );
  return [...new Set(entries.map(({ entry: [ruleId] }) => ruleId))].filter(
    (ruleId) => !javascript.has(ruleId),
  );
}

/** The third-party plugin rules the engine runs, each family with its own option and settings gate. */
export function thirdPartyRulesOnEngine(
  groups: readonly PlanGroup[],
  requests: EngineRequests,
): string[] {
  return [
    ...regexpRulesOnEngine(groups, requests),
    ...functionalRulesOnEngine(groups, requests),
    ...jsxA11yRulesOnEngine(groups, requests),
    ...requests.vitestRulesOnEngine(groups),
    ...requests.jestRulesOnEngine(groups),
    ...requests.formatjsRulesOnEngine(groups),
    ...browserTestRulesOnEngine(groups, requests),
  ];
}
