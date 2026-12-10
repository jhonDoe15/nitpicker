import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { ESLint } from 'eslint';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { fieldOf, listOf } from '../../../../shared/values/readers.mts';
import { shareLintRunState } from '../lint-run-state/lint-run-state.mts';
import { guardedEntries } from '../../preset/eslint-config/fix-guards/guarded-plugins.mts';
import { nitpickerRulesNamed } from '../../preset/eslint-plugin/plugin-rules.mts';

type BridgeRequest = {
  readonly namespace: string;
  readonly alias: string;
  readonly ruleNames: readonly string[];
};

type BridgedPlugin = { readonly meta: { readonly name: string }; readonly rules: unknown };

type PolicyRules = (ruleNames: readonly string[]) => Promise<unknown>;

export const CORE_RULES_NAMESPACE = '';
const RULES_FIELD = 'rules';
const PLUGINS_FIELD = 'plugins';

const wrapperPath = fileURLToPath(
  checkoutModuleUrl(new URL('../eslint-wrapper.config.mjs', import.meta.url)),
);
const packageRoot = fileURLToPath(new URL('../../../../', import.meta.url));
const LAYERED_POLICY_VARIABLES = [
  'NITPICKER_DIFF_ESLINT_PROJECT_LAYER',
  'NITPICKER_DIFF_ESLINT_EXTRA_POLICY_CONFIG',
];
const SHIPPED_POLICIES: ReadonlySet<string> = new Set([
  'languages/typescript/preset/defaults/eslint.config',
  ...['coding-standards', 'errors', 'logging', 'module-effects'].map(
    (name) => `languages/typescript/preset/eslint-config/policies/${name}.config`,
  ),
]);
const POLICY_PLUGINS: ReadonlyMap<string, PolicyRules> = new Map<string, PolicyRules>([
  ['nitpicker', nitpickerRulesNamed],
  [
    'regexp',
    async () => fieldOf(fieldOf(await import('eslint-plugin-regexp'), 'default'), RULES_FIELD),
  ],
]);
const runState = { shared: false };

export async function bridgedPlugin({
  namespace,
  alias,
  ruleNames,
}: BridgeRequest): Promise<BridgedPlugin> {
  if (namespace === CORE_RULES_NAMESPACE) {
    return { meta: { name: alias }, rules: coreRules(ruleNames) };
  }
  const policyRules = POLICY_PLUGINS.get(namespace);
  const rules =
    policyRules !== undefined && readsShippedPolicy(process.env)
      ? await shippedPluginRules(namespace, await policyRules(ruleNames))
      : await pluginRules(namespace);
  return { meta: { name: alias }, rules };
}

function coreRules(ruleNames: readonly string[]): Record<string, unknown> {
  const plugins = listOf(ESLint.defaultConfig).map((entry) => fieldOf(entry, PLUGINS_FIELD));
  const rules = fieldOf(
    plugins.find((plugin) => fieldOf(plugin, '@') !== undefined),
    '@',
  );
  return Object.fromEntries(
    ruleNames.map((name) => [name, fieldOf(fieldOf(rules, RULES_FIELD), name)]),
  );
}

function readsShippedPolicy(environment: NodeJS.ProcessEnv): boolean {
  const policy = environment['NITPICKER_DIFF_ESLINT_POLICY_CONFIG'] ?? '';
  const relative = path.relative(packageRoot, path.resolve(policy)).split(path.sep).join('/');
  return (
    policy.length > 0 &&
    SHIPPED_POLICIES.has(relative.replace(/\.m[jt]s$/u, '')) &&
    LAYERED_POLICY_VARIABLES.every((name) => (environment[name] ?? '').length === 0)
  );
}

function shippedPluginRules(namespace: string, rules: unknown): unknown {
  if (!runState.shared) {
    shareLintRunState(process.env);
    runState.shared = true;
  }
  const [entry] = guardedEntries([{ plugins: { [namespace]: { rules } } }]);
  return fieldOf(fieldOf(fieldOf(entry, PLUGINS_FIELD), namespace), RULES_FIELD);
}

async function pluginRules(namespace: string): Promise<unknown> {
  const loaded: unknown = await import(pathToFileURL(wrapperPath).href);
  const entries = listOf(fieldOf(loaded, 'default'));
  const plugin = fieldOf(
    fieldOf(
      entries.find((entry) => fieldOf(fieldOf(entry, PLUGINS_FIELD), namespace) !== undefined),
      PLUGINS_FIELD,
    ),
    namespace,
  );
  if (plugin === undefined) {
    throw new Error(`ESLint plugin ${namespace} is not part of the lint policy`);
  }
  return fieldOf(plugin, RULES_FIELD);
}
