import type { TSESLint } from '@typescript-eslint/utils';
import type { Rule } from 'eslint';
import { inReactTestFilesOnly } from '../../eslint-plugin/rules/react-tests/react-test-files.mts';
import { projectRunnerVocabulary } from '../../test-runner/vocabulary/runner-vocabulary.mts';
import { engineCovers, replayedByEngine } from '../../eslint-plugin/replay/engine-replay.mts';
import { isTypedReactXRule } from './rules/react-x/react-x-engine.mts';
import { accessibilityRuleNames, testingLibraryHintsFor } from './react-rules.mts';
import {
  accessibilityHints,
  accessibilityOptionOverrides,
} from './rules/accessibility/accessibility-rules.mts';
import { reactDomHints, reactWebApiHints, reactXHints } from './rules/third-party-rules.mts';
import { reactMajorFrom } from '../../dependency-versions/upgrade-note.mts';
import { untilReactUpgrade } from './rules/upgrade/until-upgrade.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { ruleNamed } from '../typed/rule-views.mts';
import { withHint, withoutFixes } from '../rule-hints.mts';
import { createdByCallOnly } from './rules/static-components.mts';
import { hooksRule } from './rules/hooks-engine.mts';
import { reactXRuleSource } from './rules/engine/unstable-values.mts';
import { perPolicy } from '../../head-policy.mts';
import { outsideKeyAttributes } from './rules/purity-outside-keys.mts';
import { outsideRecords } from './rules/filters/records/list-records.mts';
import { stringsByPlatform } from './rules/filters/string-operands.mts';
import { withHookExemptions } from './rules/filters/hooks/hook-exemptions.mts';
import { keepingDecoration } from '../../eslint-plugin/replay/decorations/replay-decoration.mts';
import { preferUserEventSetup } from './rules/testing-library/user-event-setup.mts';
import { policyPlugin } from '../registry/policy-plugins.mts';
import { withLazySourceOf } from '../registry/lazy-rules.mts';

const accessibility = policyPlugin('eslint-plugin-jsx-a11y-x');
const reactDom = policyPlugin('eslint-plugin-react-dom');
const reactWebApi = policyPlugin('eslint-plugin-react-web-api');
const reactX = policyPlugin('eslint-plugin-react-x');
const testingLibrary = policyPlugin('eslint-plugin-testing-library');

type RuleTable = Readonly<Record<string, Rule.RuleModule>>;
type Hints = Readonly<Record<string, string>>;

type PluginContext = Readonly<TSESLint.RuleContext<string, unknown[]>>;

function isContext(value: unknown): value is Rule.RuleContext & PluginContext {
  return typeof value === 'object' && value !== null && 'report' in value;
}

function isListener(value: unknown): value is Rule.RuleListener & TSESLint.RuleListener {
  return typeof value === 'object' && value !== null;
}

export function bridged<Value>(value: unknown, holds: (each: unknown) => each is Value): Value {
  if (!holds(value)) {
    throw new TypeError('The rule context or listener has an unexpected shape.');
  }
  return value;
}

function testFilesOnly(rule: Rule.RuleModule): Rule.RuleModule['create'] {
  const create = inReactTestFilesOnly((context: PluginContext): TSESLint.RuleListener =>
    bridged(rule.create(bridged(context, isContext)), isListener),
  );
  return (context) => bridged(create(bridged(context, isContext)), isListener);
}
const accessibilityRulePrefix = 'jsx-a11y-x';

function typeChecked(rule: Rule.RuleModule): Rule.RuleModule {
  const docs = { ...rule.meta?.docs, requiresTypeChecking: true };
  return keepingDecoration({ ...rule, meta: { ...rule.meta, docs } }, () => rule);
}

function hintedRules(prefix: string, rules: unknown, hints: Hints): RuleTable {
  return Object.fromEntries(
    Object.entries(hints).map(([name, hint]) => {
      const ruleId = `${prefix}/${name}`;
      const typed = isTypedReactXRule(ruleId);
      const upstream = ruleNamed(rules, name);
      const source = reactXRuleSource(ruleId, upstream);
      const rule = withoutFixes(withHint(source, hint));
      return [name, typed ? typeChecked(rule) : rule];
    }),
  );
}

function versionGated(prefix: string, rules: RuleTable): RuleTable {
  return Object.fromEntries(
    Object.entries(rules).map(([name, rule]) => {
      const from = reactMajorFrom[`${prefix}/${name}`];
      return [name, from === undefined ? rule : untilReactUpgrade(rule, from)];
    }),
  );
}

export const reactPlugins: Readonly<Record<string, { readonly rules: RuleTable }>> = {
  'react-hooks': {
    rules: {
      'rules-of-hooks': withHookExemptions(hooksRule('rules-of-hooks')),
      'exhaustive-deps': withHint(
        hooksRule('exhaustive-deps'),
        ' An exception fits only when a dependency is deliberately left out.',
      ),
    },
  },
  'react-dom': { rules: hintedRules('react-dom', reactDom.rules, reactDomHints) },
  'react-web-api': { rules: hintedRules('react-web-api', reactWebApi.rules, reactWebApiHints) },
  'react-x': {
    rules: versionGated(
      'react-x',
      hintedRules(
        'react-x',
        {
          ...reactX.rules,
          purity: outsideKeyAttributes(ruleNamed(reactX.rules, 'purity')),
          'static-components': createdByCallOnly(ruleNamed(reactX.rules, 'static-components')),
          'no-missing-key': outsideRecords(ruleNamed(reactX.rules, 'no-missing-key')),
          'no-leaked-conditional-rendering': stringsByPlatform(
            ruleNamed(reactX.rules, 'no-leaked-conditional-rendering'),
          ),
        },
        reactXHints,
      ),
    ),
  },
  'jsx-a11y': {
    rules: Object.fromEntries(
      accessibilityRuleNames.map((name) => [
        name,
        accessibilityHintFor(name) === undefined
          ? accessibilityRule(name)
          : withHint(accessibilityRule(name), String(accessibilityHintFor(name))),
      ]),
    ),
  },
};

function accessibilityRule(name: string): Rule.RuleModule {
  const ruleId = `jsx-a11y/${name}`;
  const rule = ruleNamed(fieldOf(accessibility, 'rules'), name);
  return replayedByEngine(ruleId, rule);
}

function accessibilityHintFor(name: string): string | undefined {
  const hints: Hints = accessibilityHints;
  return hints[name];
}

function recommendedOptions(name: string): readonly unknown[] {
  const rules = fieldOf(fieldOf(fieldOf(accessibility, 'configs'), 'recommended'), 'rules');
  return listOf(fieldOf(rules, `${accessibilityRulePrefix}/${name}`)).slice(1);
}

function accessibilityOverridesFor(name: string): readonly unknown[] | undefined {
  const overrides: Readonly<Record<string, readonly unknown[]>> = accessibilityOptionOverrides;
  return overrides[name];
}

export const accessibilityRuleOptions = Object.fromEntries(
  accessibilityRuleNames.map((name) => [
    `jsx-a11y/${name}`,
    ['error', ...(accessibilityOverridesFor(name) ?? recommendedOptions(name))],
  ]),
);

function testingLibraryRule(name: string, hint: string): Rule.RuleModule {
  const upstream =
    name === 'prefer-user-event-setup'
      ? preferUserEventSetup
      : ruleNamed(testingLibrary.rules, name);
  const ruleId = `testing-library/${name}`;
  const rule = withoutFixes(withHint(replayedByEngine(ruleId, upstream), hint));
  const inTestFiles = testFilesOnly(rule);
  return keepingDecoration(
    {
      ...rule,
      create: (context) =>
        engineCovers(ruleId, context) ? rule.create(context) : inTestFiles(context),
    },
    () => rule,
  );
}

const testingLibraryRules = perPolicy((): Record<string, Rule.RuleModule> =>
  Object.fromEntries(
    Object.entries(testingLibraryHintsFor(projectRunnerVocabulary())).map(([name, hint]) => [
      name,
      testingLibraryRule(name, hint),
    ]),
  ),
);

function currentTestingLibraryRule(name: string): Rule.RuleModule {
  function current(): Rule.RuleModule {
    return ruleNamed(testingLibraryRules(), name);
  }
  return keepingDecoration(
    withLazySourceOf(
      {
        get meta() {
          return { ...current().meta };
        },
        create: (context: Rule.RuleContext) => current().create(context),
      },
      current,
    ),
    current,
  );
}

const TESTING_LIBRARY_RULE_NAMES = Object.keys(
  testingLibraryHintsFor({ assertVisible: '', assertFocus: '' }),
);

export const testingLibraryPlugin = {
  rules: Object.fromEntries(
    TESTING_LIBRARY_RULE_NAMES.map((name) => [name, currentTestingLibraryRule(name)]),
  ),
};
