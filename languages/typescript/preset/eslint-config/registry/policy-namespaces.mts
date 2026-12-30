import type { ESLint } from 'eslint';
import { nitpickerRules } from '../../eslint-plugin/index.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { policyPlugin } from './policy-plugins.mts';

type Plugin = ESLint.Plugin;
type Loader = (ruleNames: readonly string[]) => Plugin | Promise<Plugin>;
type ReactPlugin = keyof typeof import('../react/react-plugins.mts').reactPlugins;

function reactPlugin(name: ReactPlugin): Loader {
  return async () => {
    const { reactPlugins } = await import('../react/react-plugins.mts');
    return reactPlugins[name] ?? {};
  };
}

async function browserTestPlugins() {
  return (await import('../test-honesty/browser-tests/browser-test-rules.mts')).browserTestPlugins;
}

/** The plugins of nitpicker's lint policy, by the namespace of their rules. */
const PLUGINS: ReadonlyMap<string, Loader> = new Map<string, Loader>([
  ['nitpicker', () => nitpickerRules],
  ['@typescript-eslint', () => policyPlugin('typescript-eslint')],
  ['vitest', () => policyPlugin('@vitest/eslint-plugin')],
  ['jest', () => policyPlugin('eslint-plugin-jest')],
  ['mocha', () => ({ rules: policyPlugin('eslint-plugin-jest').rules })],
  [
    'node-test',
    async (ruleNames) =>
      (await import('../runner/node-test-plugin.mts')).nodeTestPlugin(
        policyPlugin('eslint-plugin-jest'),
        ruleNames,
      ),
  ],
  ['regexp', async () => (await import('../regexp/regexp-plugin.mts')).regexpPlugin],
  [
    'functional',
    async () =>
      (await import('../../eslint-plugin/type-identity/functional-plugin.mts')).functionalPlugin,
  ],
  ['formatjs', async () => (await import('../i18n/i18n-plugin.mts')).i18nPlugin],
  ['cypress', async () => (await browserTestPlugins()).cypress],
  ['playwright', async () => (await browserTestPlugins()).playwright],
  ...['react-hooks', 'react-dom', 'react-web-api', 'react-x', 'jsx-a11y'].map(
    (name) => [name, reactPlugin(name)] as const,
  ),
  [
    'testing-library',
    async () => (await import('../react/react-plugins.mts')).testingLibraryPlugin,
  ],
]);

/** A rule's name in two parts: the namespace, empty for a core rule, and the name in it. */
export function splitRuleId(ruleId: string): readonly [namespace: string, name: string] {
  const separator = ruleId.lastIndexOf('/');
  return [ruleId.slice(0, Math.max(separator, 0)), ruleId.slice(separator + 1)];
}

/** The plugin of nitpicker's lint policy with this namespace, for these of its rules; undefined when it has none. */
export async function namespacePlugin(
  namespace: string,
  ruleNames: readonly string[],
): Promise<Plugin | undefined> {
  return PLUGINS.get(namespace)?.(ruleNames);
}

/** The plugins of the lint policy that have these rules, by namespace. Only their modules are loaded. */
export async function policyPluginsOf(
  ruleIds: Iterable<string>,
): Promise<ReadonlyMap<string, Plugin>> {
  const names = Map.groupBy(new Set(ruleIds), (ruleId) => splitRuleId(ruleId)[0]);
  const loaded = await Promise.all(
    [...names].map(async ([namespace, ids]) => ({
      namespace,
      plugin: await namespacePlugin(
        namespace,
        ids.map((ruleId) => splitRuleId(ruleId)[1]),
      ),
    })),
  );
  return new Map(
    loaded.flatMap(({ namespace, plugin }) =>
      plugin === undefined ? [] : [[namespace, plugin] as const],
    ),
  );
}

/** The rule of the lint policy with this name; undefined when its plugin is not among these. */
export function ruleIn(plugins: ReadonlyMap<string, Plugin>, ruleId: string): unknown {
  const [namespace, name] = splitRuleId(ruleId);
  return fieldOf(fieldOf(plugins.get(namespace), 'rules'), name);
}
