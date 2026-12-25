import type { FactProject, FileFacts } from './typed/rule-facts.mts';
import { ENGINE_PLUGIN_RULES, PLUGIN_RULE_PREFIX } from './engine-rules.mts';
import { TYPED_REACT_X_RULES } from '../../eslint-config/react/rules/react-x/react-x-engine.mts';
import { isTypedFunctionalRule, optionsOf } from '../type-identity/functional-engine.mts';

export {
  ENGINE_REGEXP_RULES,
  isRegexpRuleOnEngine,
  regexpSettings,
} from '../../eslint-config/regexp/regexp-engine.mts';
export {
  ENGINE_FUNCTIONAL_RULES,
  isFunctionalRuleOnEngine,
} from '../type-identity/functional-engine.mts';
export {
  ENGINE_REACT_X_RULES,
  isReactXRuleOnEngine,
} from '../../eslint-config/react/rules/react-x/react-x-engine.mts';
export {
  ENGINE_JSX_A11Y_RULES,
  isJsxA11yRuleOnEngine,
} from '../../eslint-config/react/rules/accessibility/accessibility-engine.mts';
export {
  ENGINE_JEST_RULES,
  jestRulesOnEngine,
  jestSettings,
} from '../../eslint-config/test-runner-engine/jest-engine.mts';
export {
  ENGINE_FORMATJS_RULES,
  formatjsRulesOnEngine,
  formatjsSettings,
} from '../../eslint-config/i18n/i18n-engine.mts';
export {
  ENGINE_VITEST_RULES,
  vitestRulesOnEngine,
  vitestSettings,
} from '../../eslint-config/vitest/vitest-engine.mts';
export {
  browserTestSettings,
  isBrowserTestRuleOnEngine,
} from '../../eslint-config/test-honesty/browser-tests/browser-test-engine.mts';

type Asked = readonly (readonly [string, string])[] | undefined;

export const ENGINE_TESTING_LIBRARY_RULES: ReadonlySet<string> = new Set([
  'testing-library/await-async-events',
  'testing-library/await-async-queries',
  'testing-library/await-async-utils',
  'testing-library/no-debugging-utils',
  'testing-library/no-global-regexp-flag-in-query',
  'testing-library/no-manual-cleanup',
  'testing-library/no-node-access',
  'testing-library/no-test-id-queries',
  'testing-library/no-unnecessary-act',
  'testing-library/no-wait-for-side-effects',
  'testing-library/no-wait-for-snapshot',
  'testing-library/prefer-presence-queries',
  'testing-library/prefer-screen-queries',
  'testing-library/prefer-user-event',
  'testing-library/prefer-user-event-setup',
]);

export const ENGINE_FIX_RULES: ReadonlySet<string> = new Set([
  'nitpicker/bounded-container-teardown',
  'nitpicker/container-pause-requires-finally-unpause',
  'nitpicker/fake-timers-require-restore',
  'nitpicker/hermetic-git-in-tests',
  'nitpicker/no-accumulator-concat',
  'nitpicker/no-comments',
  'nitpicker/no-disabled-tls-verification',
  'nitpicker/no-falsy-default',
  'nitpicker/no-io-in-loop',
  'nitpicker/no-lazy-relation-in-loop',
  'nitpicker/no-orm-query-logging',
  'nitpicker/no-raised-test-timeout',
  'nitpicker/no-test-retry',
  'nitpicker/no-unused-dom-environment',
  'nitpicker/no-whole-rows-for-one-value',
  'nitpicker/preserve-error-cause',
  'nitpicker/require-http-timeout',
  'nitpicker/require-readable-spacing',
  'nitpicker/require-test-process-timeout',
  'nitpicker/shorter-boolean-logic',
  'nitpicker/simpler-boolean-logic',
  'nitpicker/strict-boolean-expressions',
  'nitpicker/structured-catch-logging',
  'nitpicker/test-tsconfig-pins-lib-and-types',
]);

export const ENGINE_CORE_RULES: ReadonlySet<string> = new Set([
  'no-dupe-args',
  'no-octal',
  'no-restricted-syntax',
  'preserve-caught-error',
]);

export const ENGINE_TYPESCRIPT_ESLINT_RULES: ReadonlySet<string> = new Set([
  '@typescript-eslint/no-unused-private-class-members',
]);

const CORE_RULE_PREFIX = 'eslint/';

export function fixesOnEngine(ruleId: string): boolean {
  return ENGINE_FIX_RULES.has(ruleId);
}

export function isTestingLibraryRuleOnEngine(ruleId: string): boolean {
  return ENGINE_TESTING_LIBRARY_RULES.has(ruleId);
}

export function isTypescriptEslintRuleOnEngine([ruleId]: readonly [string, unknown]): boolean {
  return ENGINE_TYPESCRIPT_ESLINT_RULES.has(ruleId);
}

function pluginRuleName(ruleId: string): string | undefined {
  const name = ruleId.startsWith(PLUGIN_RULE_PREFIX)
    ? ruleId.slice(PLUGIN_RULE_PREFIX.length)
    : undefined;
  return name !== undefined && ENGINE_PLUGIN_RULES.has(name) ? name : undefined;
}

export function engineRuleName(ruleId: string): string {
  return (
    pluginRuleName(ruleId) ?? (ENGINE_CORE_RULES.has(ruleId) ? CORE_RULE_PREFIX + ruleId : ruleId)
  );
}

export function isTypedOnEngine(ruleId: string): boolean {
  return (
    TYPED_REACT_X_RULES.has(ruleId) ||
    isTypedFunctionalRule(ruleId) ||
    ENGINE_PLUGIN_RULES.get(pluginRuleName(ruleId) ?? '')?.needs === 'types'
  );
}

function factsOf(ruleId: string): FileFacts | undefined {
  return ENGINE_PLUGIN_RULES.get(pluginRuleName(ruleId) ?? '')?.facts;
}

export function runsOnEngine([ruleId, setting]: readonly [string, unknown]): boolean {
  const options = optionsOf(setting);
  const supports = ENGINE_PLUGIN_RULES.get(pluginRuleName(ruleId) ?? '')?.supports;
  return (
    ENGINE_CORE_RULES.has(ruleId) ||
    (pluginRuleName(ruleId) !== undefined &&
      (options.length === 0 || factsOf(ruleId) !== undefined) &&
      (supports === undefined || supports(options)))
  );
}

type SettingsRequest = {
  readonly rules: Readonly<Record<string, unknown>>;
  readonly filename: string;
  readonly chosen: ReadonlySet<string>;
  readonly project: FactProject;
};

function sharesFacts(ruleId: string): boolean {
  return ENGINE_PLUGIN_RULES.get(pluginRuleName(ruleId) ?? '')?.sharedFacts === true;
}

function coreSettings(
  rules: Readonly<Record<string, unknown>>,
  chosen: ReadonlySet<string>,
): string[] {
  return Object.entries(rules)
    .filter(([ruleId]) => ENGINE_CORE_RULES.has(ruleId) && chosen.has(ruleId))
    .map(
      ([ruleId, setting]) =>
        `${engineRuleName(ruleId)}.options=${JSON.stringify(optionsOf(setting))}`,
    );
}

export function engineSettings({ rules, filename, chosen, project }: SettingsRequest): string[] {
  return [...coreSettings(rules, chosen), ...pluginSettings({ rules, filename, chosen, project })];
}

function pluginSettings({ rules, filename, chosen, project }: SettingsRequest): string[] {
  const shared = [...chosen]
    .filter((ruleId) => !Object.hasOwn(rules, ruleId) && sharesFacts(ruleId))
    .map((ruleId): [string, unknown] => [ruleId, 'error']);
  return [...Object.entries(rules), ...shared].flatMap(([ruleId, setting]) => {
    const facts = chosen.has(ruleId) ? factsOf(ruleId) : undefined;
    const name = pluginRuleName(ruleId);
    return facts === undefined || name === undefined
      ? []
      : Object.entries(facts(filename, optionsOf(setting), project)).map(
          ([key, value]) => `${name}.${key}=${value}`,
        );
  });
}

export function conditionsHold(ruleId: string, conditions: Asked, filename: string): boolean {
  const answers = ENGINE_PLUGIN_RULES.get(pluginRuleName(ruleId) ?? '')?.conditions ?? {};
  return (conditions ?? []).every(([kind, value]) => {
    const condition = answers[kind];
    if (condition === undefined) {
      throw new Error(
        `The engine asked ${ruleId} about ${kind}, which none of its conditions answers.`,
      );
    }
    return condition(value, filename);
  });
}
