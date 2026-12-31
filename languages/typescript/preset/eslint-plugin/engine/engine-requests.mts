import { latestOnly } from '../../../../../shared/values/caching/latest-only.mts';
import type { EngineRule, FactProject, FileFacts } from './typed/rule-facts.mts';
import { projectDescription } from './project-description.mts';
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

function toldRule(ruleId: string): EngineRule | undefined {
  const rule = ENGINE_PLUGIN_RULES.get(pluginRuleName(ruleId) ?? '');
  const isTold = rule?.facts !== undefined || rule?.settings !== undefined || rule?.asks === true;
  return isTold ? rule : undefined;
}

export function runsOnEngine([ruleId, setting]: readonly [string, unknown]): boolean {
  const options = optionsOf(setting);
  const supports = ENGINE_PLUGIN_RULES.get(pluginRuleName(ruleId) ?? '')?.supports;
  return (
    ENGINE_CORE_RULES.has(ruleId) ||
    (pluginRuleName(ruleId) !== undefined &&
      (options.length === 0 || toldRule(ruleId) !== undefined) &&
      (supports === undefined || supports(options)))
  );
}

type GroupRequest = {
  readonly rules: Readonly<Record<string, unknown>>;
  readonly chosen: ReadonlySet<string>;
  readonly project: FactProject;
};

type SettingsRequest = GroupRequest & { readonly filename: string };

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

type RuleRequest = {
  readonly name: string;
  readonly facts: FileFacts | undefined;
  readonly options: readonly unknown[];
  readonly settings: readonly string[];
};

function named(name: string, values: Readonly<Record<string, string>> = {}): string[] {
  return Object.entries(values).map(([key, value]) => `${name}.${key}=${value}`);
}

function ruleRequests({ rules, chosen, project }: GroupRequest): RuleRequest[] {
  const shared = [...chosen]
    .filter((ruleId) => !Object.hasOwn(rules, ruleId) && sharesFacts(ruleId))
    .map((ruleId): [string, unknown] => [ruleId, 'error']);
  return [...Object.entries(rules), ...shared].flatMap(([ruleId, setting]) => {
    const rule = chosen.has(ruleId) ? toldRule(ruleId) : undefined;
    const name = pluginRuleName(ruleId);
    const options = optionsOf(setting);
    return rule === undefined || name === undefined
      ? []
      : [
          {
            name,
            facts: rule.facts,
            options,
            settings: [
              ...named(name, rule.settings?.(options, project)),
              ...(rule.asks === true ? [`facts:${name}=${JSON.stringify(options)}`] : []),
            ],
          },
        ];
  });
}

function askedAbout(project: FactProject, requests: readonly RuleRequest[]): string[] {
  const asks = requests.some(({ settings }) => settings.some((text) => text.startsWith('facts:')));
  return asks ? [`project=${projectDescription(project)}`] : [];
}

const latestGroup = latestOnly(
  (group: GroupRequest) => {
    const requests = ruleRequests(group);
    return {
      shared: [
        ...coreSettings(group.rules, group.chosen),
        ...askedAbout(group.project, requests),
        ...requests.flatMap(({ settings }) => settings),
      ],
      perFile: requests.filter(({ facts }) => facts !== undefined),
    };
  },
  (left, right) =>
    left.rules === right.rules && left.chosen === right.chosen && left.project === right.project,
);

/** The settings of a file. What a rule is told about every file is worked out once for the calls that share it. */
export function engineSettings({ filename, ...group }: SettingsRequest): string[] {
  const { shared, perFile } = latestGroup(group);
  return [
    ...shared,
    ...perFile.flatMap(({ name, facts, options }) =>
      named(name, facts?.(filename, options, group.project)),
    ),
  ];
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
