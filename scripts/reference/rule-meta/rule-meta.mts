import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import * as prettier from 'prettier';
import { eslintPluginRules } from '../eslint-registry.mjs';
import {
  type Reference,
  encodedText,
} from '../../../languages/typescript/preset/eslint-config/registry/data/rule-data.mts';
import { pickField } from '../../../languages/typescript/preset/eslint-config/registry/lazy-loading.mts';
import {
  NITPICKER,
  PARSER_PACKAGES,
  PLUGIN_PACKAGES,
  parserSource,
  pluginSource,
} from '../../../languages/typescript/preset/eslint-config/registry/plugin-sources.mts';
import { fieldOf, fieldsOf } from '../../../shared/values/readers.mts';

type Fields = Readonly<Record<string, unknown>>;
type PluginRule = { readonly id: string; readonly file: string };

const REGISTRY = 'languages/typescript/preset/eslint-config/registry';
export const RULE_META_FILE = `${REGISTRY}/data/rule-meta.generated.json`;
const PLUGIN_FOLDER = 'languages/typescript/preset/eslint-plugin';
const RULE_FIELDS_LEFT_OUT: ReadonlySet<string> = new Set(['meta', 'create']);
const SHARED_CONFIGS: Readonly<Record<string, readonly [string, string]>> = {
  'typescript-eslint/strictTypeChecked': ['typescript-eslint', 'strictTypeChecked'],
  '@vitest/eslint-plugin/env': ['@vitest/eslint-plugin', 'env'],
  '@vitest/eslint-plugin/recommended': ['@vitest/eslint-plugin', 'recommended'],
  'eslint-plugin-jsx-a11y-x/recommended': ['eslint-plugin-jsx-a11y-x', 'recommended'],
};

function plainFields(value: unknown, omitted: ReadonlySet<string> = new Set()): Fields {
  return Object.fromEntries(
    Object.entries(fieldsOf(value)).filter(
      ([key, field]) => !omitted.has(key) && typeof field !== 'function' && field !== undefined,
    ),
  );
}

function ruleEntry(rule: unknown, file: string | undefined): Fields {
  const fields = plainFields(rule, RULE_FIELDS_LEFT_OUT);
  const meta = fieldOf(rule, 'meta');
  const entry = { file, meta, fields: Object.keys(fields).length === 0 ? undefined : fields };
  return Object.fromEntries(Object.entries(entry).filter(([, value]) => value !== undefined));
}

function sortedRules(rules: unknown, fileOf: (name: string) => string | undefined): Fields {
  const table = fieldsOf(rules);
  return Object.fromEntries(
    Object.keys(table)
      .toSorted()
      .map((name) => [name, ruleEntry(table[name], fileOf(name))]),
  );
}

function packagedFile(file: string): string {
  return file.replace(/^\.\//u, '').replace(/\.mts$/u, '.mjs');
}

async function ruleModule(repositoryRoot: string, file: string): Promise<unknown> {
  const loaded: unknown = await import(
    pathToFileURL(path.join(repositoryRoot, PLUGIN_FOLDER, file)).href
  );
  return fieldOf(loaded, 'rule');
}

async function nitpickerPlugin(repositoryRoot: string): Promise<Fields> {
  const rules: readonly PluginRule[] = eslintPluginRules(repositoryRoot);
  const modules = await Promise.all(
    rules.map(async ({ id, file }) => [id, await ruleModule(repositoryRoot, file)] as const),
  );
  const files = new Map(rules.map(({ id, file }) => [id, packagedFile(file)]));
  return {
    meta: { name: NITPICKER, version: '0.1.0' },
    rules: sortedRules(Object.fromEntries(modules), (id) => files.get(id)),
  };
}

type Collected = {
  readonly references: Map<unknown, Reference>;
  readonly modules: Map<string, unknown>;
};

async function packagePlugin(key: string, collected: Collected): Promise<Fields> {
  const source = pluginSource(key);
  const module: unknown = await import(source.url);
  const plugin = source.pick(module);
  collected.modules.set(key, module);
  collected.references.set(plugin, { $plugin: key });
  const meta = fieldOf(plugin, 'meta');
  return {
    ...(meta === undefined ? {} : { meta }),
    rules: sortedRules(fieldOf(plugin, 'rules'), () => undefined),
  };
}

async function packageParser(key: string, collected: Collected): Promise<Fields> {
  const source = parserSource(key);
  const parser = source.pick(await import(source.url));
  collected.references.set(parser, { $parser: key });
  const methods = Object.entries(fieldsOf(parser))
    .filter(([, value]) => typeof value === 'function')
    .map(([name]) => name);
  return { fields: plainFields(parser), methods: methods.toSorted() };
}

async function eachSorted(
  keys: readonly string[],
  read: (key: string) => Promise<Fields>,
): Promise<Fields> {
  const entries: (readonly [string, Fields])[] = [];
  for (const key of keys.toSorted()) {
    entries.push([key, await read(key)]);
  }
  return Object.fromEntries(entries);
}

function sharedConfigs(modules: ReadonlyMap<string, unknown>): Fields {
  return Object.fromEntries(
    Object.entries(SHARED_CONFIGS).map(([key, [packageKey, name]]) => [
      key,
      fieldOf(pickField(modules.get(packageKey), 'configs'), name),
    ]),
  );
}

function installRoot(): string {
  const entry = fileURLToPath(import.meta.resolve('eslint'));
  return entry.slice(0, entry.indexOf(`${path.sep}node_modules${path.sep}`));
}

export function withoutRoots(text: string, roots: readonly string[]): string {
  return roots
    .map((root) => JSON.stringify(`${root}${path.sep}`).slice(1, -1))
    .toSorted((left, right) => right.length - left.length)
    .reduce((shortened, prefix) => shortened.replaceAll(prefix, ''), text);
}

async function ruleMetaText(repositoryRoot: string): Promise<string> {
  const collected: Collected = { references: new Map(), modules: new Map() };
  const packages = await eachSorted(Object.keys(PLUGIN_PACKAGES), (key) =>
    packagePlugin(key, collected),
  );
  const parsers = await eachSorted(Object.keys(PARSER_PACKAGES), (key) =>
    packageParser(key, collected),
  );
  const plugins = { [NITPICKER]: await nitpickerPlugin(repositoryRoot), ...packages };
  const configs = sharedConfigs(collected.modules);
  return withoutRoots(encodedText({ plugins, parsers, configs }, collected.references), [
    repositoryRoot,
    installRoot(),
  ]);
}

/** The text of the committed registry data, as Prettier formats it. */
export async function ruleMetaSource(repositoryRoot: string): Promise<string> {
  const target = path.join(repositoryRoot, RULE_META_FILE);
  const options = await prettier.resolveConfig(target);
  return prettier.format(await ruleMetaText(repositoryRoot), {
    ...options,
    filepath: target,
  });
}
