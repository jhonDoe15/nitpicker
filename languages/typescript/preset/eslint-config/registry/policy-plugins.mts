import type { ESLint, Linter, Rule } from 'eslint';
import { fieldOf, fieldsOf, listOf } from '../../../../../shared/values/readers.mts';
import { pluginRule } from '../../eslint-plugin/plugin-rules.mts';
import { decodedValue, readRuleData, type Reference } from './data/rule-data.mts';
import {
  type ParserData,
  type RuleData,
  lazyParser,
  lazyRule,
  preloadLazy,
} from './lazy-rules.mts';
import { NITPICKER, nitpickerRuleSource, parserSource, pluginSource } from './plugin-sources.mts';

type RuleTable = Readonly<Record<string, Rule.RuleModule>>;

/** An ESLint plugin of the lint policy: its rules, each loaded on first use. */
export type PolicyPlugin = ESLint.Plugin & { readonly meta: Fields; readonly rules: RuleTable };

/** A parser of the lint policy, loaded on its first call. */
export type PolicyParser = Linter.Parser & {
  readonly parseForESLint: (code: string, options?: unknown) => Linter.ESLintParseResult;
};

type Fields = Readonly<Record<string, unknown>>;

const state: {
  data: unknown;
  readonly plugins: Map<string, PolicyPlugin>;
  readonly views: Map<string, PolicyPlugin>;
  readonly parsers: Map<string, PolicyParser>;
} = { data: undefined, plugins: new Map(), views: new Map(), parsers: new Map() };

const CONFIGS_SECTION = 'configs';

function ruleData(): unknown {
  state.data ??= readRuleData();
  return state.data;
}

function unknownKey(kind: string, key: string): never {
  throw new Error(`nitpicker's lint policy registry has no ${kind} ${key}: run npm run gen:rules`);
}

function sectionEntry(section: string, key: string): Fields {
  const entry: unknown = fieldOf(fieldOf(ruleData(), section), key);
  return typeof entry === 'object' && entry !== null ? fieldsOf(entry) : unknownKey(section, key);
}

function decoded(value: unknown): unknown {
  return decodedValue(value, resolved);
}

function resolved(reference: Reference): unknown {
  return '$plugin' in reference ? policyPlugin(reference.$plugin) : policyParser(reference.$parser);
}

function dataOfRule(value: unknown): RuleData {
  const meta = fieldOf(value, 'meta');
  const fields = fieldOf(value, 'fields');
  return {
    ...(meta === undefined ? {} : { meta: fieldsOf(decoded(meta)) }),
    ...(fields === undefined ? {} : { fields: fieldsOf(decoded(fields)) }),
  };
}

function thirdPartyRules(key: string, rules: Fields): RuleTable {
  const source = pluginSource(key);
  return Object.fromEntries(
    Object.entries(rules).map(([name, value]) => [
      name,
      lazyRule(
        { url: source.url, pick: (module) => fieldOf(fieldOf(source.pick(module), 'rules'), name) },
        dataOfRule(value),
      ),
    ]),
  );
}

function nitpickerRuleTable(rules: Fields): RuleTable {
  return Object.fromEntries(
    Object.entries(rules).map(([name, value]) =>
      pluginRule(
        name,
        lazyRule(nitpickerRuleSource(String(fieldOf(value, 'file'))), dataOfRule(value)),
      ),
    ),
  );
}

function builtPlugin(key: string): PolicyPlugin {
  const entry = sectionEntry('plugins', key);
  const rules = fieldsOf(entry['rules']);
  return {
    meta: fieldsOf(decoded(entry['meta'])),
    rules: key === NITPICKER ? nitpickerRuleTable(rules) : thirdPartyRules(key, rules),
  };
}

function builtPluginNamed(key: string): PolicyPlugin {
  const known = state.plugins.get(key);
  if (known !== undefined) {
    return known;
  }
  const built = builtPlugin(key);
  state.plugins.set(key, built);
  return built;
}

/**
 * The lint policy's plugin with this registry key (an npm package name, or `nitpicker`): one object per process,
 * which reads the registry data on its first use and loads each rule's module when ESLint first creates the rule.
 */
export function policyPlugin(key: string): PolicyPlugin {
  const known = state.views.get(key);
  if (known !== undefined) {
    return known;
  }
  const view: PolicyPlugin = {
    get meta() {
      return builtPluginNamed(key).meta;
    },
    get rules() {
      return builtPluginNamed(key).rules;
    },
  };
  Object.defineProperty(view, CONFIGS_SECTION, {
    get: () => sharedConfigsOf(key),
    enumerable: false,
  });
  state.views.set(key, view);
  return view;
}

function isPolicyParser(value: unknown): value is PolicyParser {
  return typeof fieldOf(value, 'parseForESLint') === 'function';
}

function policyParser(key: string): PolicyParser {
  const known = state.parsers.get(key);
  if (known !== undefined) {
    return known;
  }
  const entry = sectionEntry('parsers', key);
  const data: ParserData = {
    fields: fieldsOf(decoded(entry['fields'])),
    methods: listOf(entry['methods']).map(String),
  };
  const built = lazyParser(parserSource(key), data);
  if (!isPolicyParser(built)) {
    throw new TypeError(`The registry data of the parser ${key} names no parseForESLint method`);
  }
  state.parsers.set(key, built);
  return built;
}

function sharedConfigsOf(key: string): Readonly<Record<string, unknown>> {
  const prefix = `${key}/`;
  const configs = Object.entries(fieldsOf(fieldOf(ruleData(), CONFIGS_SECTION))).filter(([name]) =>
    name.startsWith(prefix),
  );
  if (configs.length === 0) {
    unknownKey('configs of', key);
  }
  return Object.fromEntries(
    configs.map(([name, value]) => [name.slice(prefix.length), decoded(value)]),
  );
}

function sharedConfig(key: string): unknown {
  return decoded(fieldOf(fieldOf(ruleData(), CONFIGS_SECTION), key) ?? unknownKey('config', key));
}

function policyConfig(key: string): Linter.Config[] {
  return listOf(sharedConfig(key)).map((entry) => fieldsOf(entry));
}

/** A shared configuration object a plugin package exports, such as `@vitest/eslint-plugin/recommended`. */
export function policySharedConfig(key: string): Linter.Config {
  const config = sharedConfig(key);
  if (typeof config !== 'object' || config === null || Array.isArray(config)) {
    throw new TypeError(`The shared configuration ${key} is not one configuration object`);
  }
  return fieldsOf(config);
}

/** The rule `name` of the lint policy's plugin `key`; a name the plugin lacks is an error. */
export function policyRule(key: string, name: string): Rule.RuleModule {
  const rule = policyPlugin(key).rules[name];
  if (rule === undefined) {
    throw new Error(`The plugin ${key} has no rule ${name}`);
  }
  return rule;
}

function enabledRuleIds(entries: readonly Fields[]): string[] {
  const settings = entries.flatMap((entry) => Object.entries(fieldsOf(entry['rules'])));
  return [...new Set(settings.filter(([, setting]) => !isOff(setting)).map(([ruleId]) => ruleId))];
}

function isOff(setting: unknown): boolean {
  const severity: unknown = Array.isArray(setting) ? setting[0] : setting;
  return severity === 'off' || severity === 0;
}

function ruleOf(plugins: ReadonlyMap<string, unknown>, ruleId: string): unknown {
  const separator = ruleId.lastIndexOf('/');
  if (separator === -1) {
    return undefined;
  }
  const rules = fieldOf(plugins.get(ruleId.slice(0, separator)), 'rules');
  return fieldOf(rules, ruleId.slice(separator + 1));
}

/**
 * Loads, with `import()`, the modules of the lazy rules any entry enables and of the lazy parsers the entries use,
 * so linting with these entries never loads a module synchronously. Gives the URLs of the modules it loaded.
 */
export async function preloadPolicyEntries(entries: readonly Fields[]): Promise<string[]> {
  const plugins = new Map(entries.flatMap((entry) => Object.entries(fieldsOf(entry['plugins']))));
  const parsers = entries.map((entry) => fieldOf(fieldOf(entry, 'languageOptions'), 'parser'));
  const rules = enabledRuleIds(entries).map((ruleId) => ruleOf(plugins, ruleId));
  const loaded = await Promise.all([...new Set([...parsers, ...rules])].map(preloadLazy));
  return [...new Set(loaded.filter((url) => url !== undefined))];
}

/** The parts of `typescript-eslint` the lint policy uses, each read from the registry when first used. */
export const tseslint = {
  get plugin(): PolicyPlugin {
    return policyPlugin('typescript-eslint');
  },
  get parser(): PolicyParser {
    return policyParser('typescript-eslint');
  },
  configs: {
    get strictTypeChecked(): Linter.Config[] {
      return policyConfig('typescript-eslint/strictTypeChecked');
    },
  },
};

/** nitpicker's own plugin as the lint policy uses it: each rule loaded when ESLint first creates it. */
export const nitpickerRules: PolicyPlugin = policyPlugin(NITPICKER);
