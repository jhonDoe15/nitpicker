import type { ESLint, Linter } from 'eslint';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { policyPluginsOf, splitRuleId } from '../registry/policy-namespaces.mts';
import { tseslint } from '../registry/policy-plugins.mts';
import { hasFields } from '../runner/node-test-plugin.mts';
import { engineAnswer } from './engine-question.mts';
import { policyRequest } from './policy-request.mts';

/** An entry of the lint policy as the engine writes it. */
type PolicyEntry = {
  readonly name: string | null;
  readonly scope: {
    readonly files: NonNullable<Linter.Config['files']> | null;
    readonly ignores: NonNullable<Linter.Config['ignores']> | null;
    readonly onlyIgnores: boolean;
  };
  readonly rules: Linter.RulesRecord;
  readonly settings: NonNullable<Linter.Config['settings']> | null;
  readonly globals: Linter.Globals;
  readonly noInlineConfig: boolean | null;
  readonly projects: readonly string[] | null;
};

type Plugins = ReadonlyMap<string, ESLint.Plugin>;

const TYPESCRIPT_ENTRY: Linter.Config = {
  languageOptions: { parser: tseslint.parser, sourceType: 'module' },
  plugins: { '@typescript-eslint': tseslint.plugin },
};

function isPolicyEntry(value: unknown): value is PolicyEntry {
  return hasFields(value, ['scope', 'rules', 'globals']);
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
  return { globals, ...(projects === null ? {} : { parserOptions }) };
}

function eslintEntry(entry: PolicyEntry, plugins: Plugins, folder: string): Linter.Config {
  const { name, scope, rules, settings, noInlineConfig } = entry;
  return {
    ...(name === null ? {} : { name }),
    ...(scope.files === null ? {} : { files: scope.files }),
    ...(scope.ignores === null ? {} : { ignores: scope.ignores }),
    ...(scope.onlyIgnores
      ? {}
      : {
          rules,
          languageOptions: languageOptionsOf(entry, folder),
          plugins: pluginsOf(entry, plugins),
        }),
    ...(settings === null ? {} : { settings }),
    ...(noInlineConfig === null ? {} : { linterOptions: { noInlineConfig } }),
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
  if (!Array.isArray(answer) || !answer.every(isPolicyEntry)) {
    throw new TypeError('The engine did not answer with the entries of the lint policy');
  }
  const plugins = await policyPluginsOf(answer.flatMap(({ rules }) => Object.keys(rules)));
  return [TYPESCRIPT_ENTRY, ...answer.map((entry) => eslintEntry(entry, plugins, folder))];
}
