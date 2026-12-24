import path from 'node:path';
import { configModuleUrl } from '../../../shared/processes/run-hosts/fresh-modules.mts';
import { checkoutModulePath as untypedCheckoutModulePath } from '../../../shared/paths/checkout-module.mts';
import { layeredPolicy as untypedLayeredPolicy } from './lint-engine/project-layer.mts';
import { fieldOf, fieldsOf, listOf, parseJson, textsOf } from '../../../shared/values/readers.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import { isParser, releasingChildren } from './lint-engine/memory/released-children.mts';
import { shareLintRunState } from './lint-run-state/lint-run-state.mts';
import { guardedEntries } from '../preset/eslint-config/fix-guards/guarded-plugins.mts';
import { preloadUnlessMetadataOnly } from '../preset/eslint-config/registry/policy-plugins.mts';

const checkoutModulePath: (file: string) => string = untypedCheckoutModulePath;

const DEFAULT_EXPORT = 'default';

type PolicyEntry = Readonly<Record<string, unknown>>;

const layeredPolicy: (
  entries: readonly PolicyEntry[],
  environment: Environment,
) => Promise<PolicyEntry[]> = untypedLayeredPolicy;

const policyConfigPath = requiredEnvironmentPath('NITPICKER_DIFF_ESLINT_POLICY_CONFIG');
const projectRoot = requiredEnvironmentPath('NITPICKER_DIFF_ESLINT_PROJECT_ROOT');
const projectConfigPath = optionalEnvironmentPath('NITPICKER_DIFF_ESLINT_PROJECT_CONFIG');
const policyModule: unknown = await import(
  configModuleUrl(checkoutModulePath(policyConfigPath), process.env)
);

const extraPolicyPath = optionalEnvironmentPath('NITPICKER_DIFF_ESLINT_EXTRA_POLICY_CONFIG');
const extraPolicyModule: unknown =
  extraPolicyPath === undefined
    ? undefined
    : await import(configModuleUrl(checkoutModulePath(extraPolicyPath), process.env));

assertFlatConfigurations(policyModule, extraPolicyModule);

const selectedRules = selectedRuleIds(process.env['NITPICKER_DIFF_ESLINT_ONLY_RULES']);

shareLintRunState(process.env);

const wrappedEntries = guardedEntries(
  (
    await layeredPolicy(
      [...entriesOf(policyModule), ...scopedEntries(extraPolicyModule)],
      process.env,
    )
  ).map((entry) => rebaseTypeScriptProject(entry, projectRoot, projectConfigPath)),
);

await preloadUnlessMetadataOnly(wrappedEntries, import.meta.url);

export default wrappedEntries;

function assertFlatConfigurations(policy: unknown, extra: unknown): void {
  if (!(
    Array.isArray(fieldOf(policy, DEFAULT_EXPORT)) &&
    Array.isArray(fieldOf(extra, DEFAULT_EXPORT) ?? [])
  )) {
    throw new TypeError(`ESLint policy ${policyConfigPath} must export a flat configuration array`);
  }
}

function entriesOf(module: unknown): PolicyEntry[] {
  return listOf(fieldOf(module, DEFAULT_EXPORT)).map(fieldsOf);
}

function isIgnoreOnly(entry: PolicyEntry) {
  return Object.keys(entry).join() === 'ignores';
}

function scopedEntries(module: unknown) {
  const entries = entriesOf(module);
  const ignores = entries.filter(isIgnoreOnly).flatMap((entry) => listOf(entry['ignores']));
  return entries
    .filter((entry) => !isIgnoreOnly(entry))
    .map((entry) => ({ ...entry, ignores: [...listOf(entry['ignores']), ...ignores] }));
}

function selectedRuleIds(selection: string | undefined) {
  return selection === undefined || selection.length === 0
    ? undefined
    : new Set(textsOf(parseJson(selection)));
}

function withSelectedRules(entry: PolicyEntry) {
  if (selectedRules === undefined || entry['rules'] === undefined) {
    return entry;
  }
  return {
    ...entry,
    rules: Object.fromEntries(
      Object.entries(fieldsOf(entry['rules'])).map(([ruleId, setting]) => [
        ruleId,
        selectedRules.has(ruleId) ? setting : 'off',
      ]),
    ),
  };
}

function rebaseTypeScriptProject(
  policyEntry: PolicyEntry,
  root: string,
  configPath: string | undefined,
) {
  const entry = withSelectedRules(policyEntry);
  const languageOptions = fieldsOf(entry['languageOptions']);
  const parserOptions = fieldsOf(languageOptions['parserOptions']);
  if (parserOptions['tsconfigRootDir'] === undefined) {
    return entry;
  }

  return {
    ...entry,
    languageOptions: {
      ...languageOptions,
      ...(parserOptions['project'] ? releasedParser(languageOptions['parser']) : {}),
      parserOptions: {
        ...parserOptions,
        project: parserOptions['project']
          ? (configPath ?? parserOptions['project'])
          : parserOptions['project'],
        tsconfigRootDir: root,
      },
    },
  };
}

function releasedParser(parser: unknown) {
  return isParser(parser) ? { parser: releasingChildren(parser) } : {};
}

function requiredEnvironmentPath(name: string) {
  const value = process.env[name];
  if (value === undefined || value.length === 0) {
    throw new Error(`${name} is required`);
  }
  return path.resolve(value);
}

function optionalEnvironmentPath(name: string) {
  const value = process.env[name];
  return value === undefined || value.length === 0 ? undefined : path.resolve(value);
}
