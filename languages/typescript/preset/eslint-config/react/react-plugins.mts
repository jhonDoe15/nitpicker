import type { TSESLint } from '@typescript-eslint/utils';
import type { Rule } from 'eslint';
import accessibility from 'eslint-plugin-jsx-a11y-x';
import reactDom from 'eslint-plugin-react-dom';
import reactWebApi from 'eslint-plugin-react-web-api';
import reactX from 'eslint-plugin-react-x';
import testingLibrary from 'eslint-plugin-testing-library';
import { inReactTestFilesOnly } from '../../eslint-plugin/rules/react-tests/react-test-files.mts';
import { projectRunnerVocabulary } from '../../test-runner/vocabulary/typed-vocabulary.mts';
import { engineCovers, replayedByEngine } from '../../eslint-plugin/replay/engine-replay.mts';
import { isTypedOnEngine } from '../../eslint-plugin/engine/engine-requests.mts';
import { accessibilityRuleNames, testingLibraryHintsFor } from './react-rules.mts';
import { accessibilityHints, accessibilityOptionOverrides } from './rules/accessibility-rules.mts';
import { ENGINE_JSX_A11Y_RULES } from './rules/accessibility-engine.mts';
import { reactDomHints, reactWebApiHints, reactXHints } from './rules/third-party-rules.mts';
import { reactMajorFrom } from '../../dependency-versions/upgrade-note.mts';
import { untilReactUpgrade } from './rules/upgrade/until-upgrade.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { ruleNamed, withHint, withoutFixes } from '../typed/rule-views.mts';
import { createdByCallOnly } from './rules/static-components.mts';
import { hooksRule } from './rules/hooks-engine.mts';
import { reactXRuleSource } from './rules/engine/unstable-values.mts';
import { perPolicy } from '../../head-policy.mts';
import { outsideKeyAttributes } from './rules/purity-outside-keys.mts';
import { outsideRecords } from './rules/filters/records/list-records.mts';
import { stringsByPlatform } from './rules/filters/string-operands.mts';
import { withHookExemptions } from './rules/filters/hooks/hook-exemptions.mts';
import { keepingDecoration } from '../../eslint-plugin/replay/decorations/replay-decoration.mts';

type Node = MemberExpression['object'];
type Program = Parameters<NonNullable<Rule.RuleListener['Program']>>[0];
type CallExpression = Parameters<NonNullable<Rule.RuleListener['CallExpression']>>[0];
type ImportDeclaration = Extract<Program['body'][number], { type: 'ImportDeclaration' }>;
type MemberExpression = Extract<CallExpression['callee'], { type: 'MemberExpression' }>;

type RuleTable = Readonly<Record<string, Rule.RuleModule>>;
type Hints = Readonly<Record<string, string>>;
type Locals = { readonly named: string | undefined; readonly namespace: string | undefined };

type PluginContext = Readonly<TSESLint.RuleContext<string, unknown[]>>;

function isContext(value: unknown): value is Rule.RuleContext & PluginContext {
  return typeof value === 'object' && value !== null && 'report' in value;
}

function isListener(value: unknown): value is Rule.RuleListener & TSESLint.RuleListener {
  return typeof value === 'object' && value !== null;
}

function bridged<Value>(value: unknown, holds: (each: unknown) => each is Value): Value {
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
      const typed = isTypedOnEngine(ruleId);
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
  return ENGINE_JSX_A11Y_RULES.has(ruleId) ? replayedByEngine(ruleId, rule) : rule;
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

const USER_EVENT_MODULE = '@testing-library/user-event';

function isUserEventImport(statement: Program['body'][number]): statement is ImportDeclaration {
  return statement.type === 'ImportDeclaration' && statement.source.value === USER_EVENT_MODULE;
}

function userEventImports(program: Program): ImportDeclaration[] {
  return program.body.filter(isUserEventImport);
}

function namedUserEvent(declaration: ImportDeclaration): string | undefined {
  return declaration.specifiers.find(
    (specifier) =>
      specifier.type === 'ImportSpecifier' &&
      specifier.imported.type === 'Identifier' &&
      specifier.imported.name === 'userEvent',
  )?.local.name;
}

function namespaceUserEvent(declaration: ImportDeclaration): string | undefined {
  return declaration.specifiers.find(({ type }) => type === 'ImportNamespaceSpecifier')?.local.name;
}

const namespaceMembers = new Set(['userEvent', 'default']);

function propertyName(property: MemberExpression['property']): string | undefined {
  return 'name' in property ? property.name : undefined;
}

function isUserEventReceiver(node: Node, locals: Locals): boolean {
  if (node.type === 'Identifier') {
    return node.name === locals.named;
  }
  return (
    node.type === 'MemberExpression' &&
    !node.computed &&
    node.object.type === 'Identifier' &&
    node.object.name === locals.namespace &&
    namespaceMembers.has(String(propertyName(node.property)))
  );
}

function directCall(node: CallExpression, locals: Locals): MemberExpression | undefined {
  const { callee } = node;
  return callee.type === 'MemberExpression' &&
    !callee.computed &&
    isUserEventReceiver(callee.object, locals) &&
    propertyName(callee.property) !== 'setup'
    ? callee
    : undefined;
}

function withNamedUserEventImport(rule: Rule.RuleModule): Rule.RuleModule {
  return {
    ...rule,
    create(context) {
      const upstream = rule.create(context);
      const imports = userEventImports(context.sourceCode.ast);
      const hasDefault = imports.some((declaration) =>
        declaration.specifiers.some(({ type }) => type === 'ImportDefaultSpecifier'),
      );
      const locals = {
        named: imports.map(namedUserEvent).find((name) => name !== undefined),
        namespace: imports.map(namespaceUserEvent).find((name) => name !== undefined),
      };
      if (hasDefault || (locals.named === undefined && locals.namespace === undefined)) {
        return upstream;
      }
      return {
        ...upstream,
        CallExpression(node) {
          upstream.CallExpression?.(node);
          const callee = directCall(node, locals);
          if (callee !== undefined) {
            context.report({
              node: callee,
              messageId: 'preferUserEventSetup',
              data: { method: String(propertyName(callee.property)) },
            });
          }
        },
      };
    },
  };
}

const extendedTestingLibraryRules = {
  'prefer-user-event-setup': withNamedUserEventImport(
    ruleNamed(testingLibrary.rules, 'prefer-user-event-setup'),
  ),
};

function testingLibraryRule(name: string, hint: string): Rule.RuleModule {
  const upstream =
    name === 'prefer-user-event-setup'
      ? extendedTestingLibraryRules['prefer-user-event-setup']
      : ruleNamed(testingLibrary.rules, name);
  const ruleId = `testing-library/${name}`;
  const replayed = replayedByEngine(ruleId, upstream);
  const rule = withoutFixes(withHint(replayed, hint));
  const inTestFiles = testFilesOnly(rule);
  const create: Rule.RuleModule['create'] = (context) =>
    engineCovers(ruleId, context) ? rule.create(context) : inTestFiles(context);
  return keepingDecoration({ ...rule, create }, () => rule);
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
  const current = (): Rule.RuleModule => ruleNamed(testingLibraryRules(), name);
  return keepingDecoration(
    {
      get meta() {
        return { ...current().meta };
      },
      create: (context) => current().create(context),
    },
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
