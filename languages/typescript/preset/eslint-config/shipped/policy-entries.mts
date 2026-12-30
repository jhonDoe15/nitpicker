import type { ESLint, Linter } from 'eslint';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { fieldOf, fieldsOf, listOf } from '../../../../../shared/values/readers.mts';
import { policyPluginsOf, splitRuleId } from '../namespaces/policy-namespaces.mts';
import { tseslint } from '../registry/policy-plugins.mts';
import { hasFields } from '../runner/node-test-plugin.mts';
import { engineAnswer } from './engine-question.mts';
import { policyRequest } from './policy-request.mts';

type PolicyEntry = Pick<Linter.Config, 'name' | 'settings'> & {
  readonly scope: Pick<Linter.Config, 'files' | 'ignores'> & { readonly onlyIgnores: boolean };
  readonly rules: Linter.RulesRecord;
  readonly globals: Linter.Globals;
  readonly noInlineConfig?: true;
  readonly projects?: readonly string[];
};

type Plugins = ReadonlyMap<string, ESLint.Plugin>;

const TYPESCRIPT_ENTRY: Linter.Config = {
  languageOptions: { parser: tseslint.parser, sourceType: 'module' },
  plugins: { '@typescript-eslint': tseslint.plugin },
};

function isPolicyEntry(value: unknown): value is PolicyEntry {
  return hasFields(value, ['scope', 'rules', 'globals']);
}

function withoutNulls(value: unknown): Readonly<Record<string, unknown>> {
  return Object.fromEntries(Object.entries(fieldsOf(value)).filter(([, field]) => field !== null));
}

function entriesIn(answer: unknown): PolicyEntry[] {
  const entries = listOf(answer).map((entry) => ({
    ...withoutNulls(entry),
    scope: withoutNulls(fieldOf(entry, 'scope')),
  }));
  if (Array.isArray(answer) && entries.every(isPolicyEntry)) {
    return entries;
  }
  throw new TypeError('The engine did not answer with the entries of the lint policy');
}

function pluginsOf(
  { rules }: PolicyEntry,
  plugins: Plugins,
): NonNullable<Linter.Config['plugins']> {
  const namespaces = new Set(Object.keys(rules).map((ruleId) => splitRuleId(ruleId)[0]));
  return Object.fromEntries([...plugins].filter(([namespace]) => namespaces.has(namespace)));
}

function languageOptionsOf({ globals, projects }: PolicyEntry, folder: string) {
  const parserOptions = { project: projects, tsconfigRootDir: folder };
  return { globals, ...(projects === undefined ? {} : { parserOptions }) };
}

function eslintEntry(entry: PolicyEntry, plugins: Plugins, folder: string): Linter.Config {
  const { name, scope, rules, settings, noInlineConfig } = entry;
  const { onlyIgnores, ...globs } = scope;
  return {
    ...(name === undefined ? {} : { name }),
    ...globs,
    ...(onlyIgnores
      ? {}
      : {
          rules,
          languageOptions: languageOptionsOf(entry, folder),
          plugins: pluginsOf(entry, plugins),
        }),
    ...(settings === undefined ? {} : { settings }),
    ...(noInlineConfig === undefined ? {} : { linterOptions: { noInlineConfig } }),
  };
}

/**
 * Nitpicker's lint policy for the project in `root` as an ESLint config. The engine has the policy as data; this
 * adds what only Node has: the plugins and the parser. `folder` holds the tsconfig file the typed entries name.
 */
export async function policyEntries(
  root: string,
  { environment, folder }: { readonly environment: Environment; readonly folder: string },
  asked: (root: string, environment: Environment) => Promise<string> | string = policyRequest,
): Promise<Linter.Config[]> {
  const answer = await engineAnswer(environment, {
    command: 'typescript-lint-policy',
    about: root,
    told: await asked(root, environment),
  });
  const entries = entriesIn(answer);
  const plugins = await policyPluginsOf(entries.flatMap(({ rules }) => Object.keys(rules)));
  return [TYPESCRIPT_ENTRY, ...entries.map((entry) => eslintEntry(entry, plugins, folder))];
}
