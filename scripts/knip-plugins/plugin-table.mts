import { createRequire } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { isPlainObject } from '../../shared/values/readers.mts';

type Enabler = string | { readonly regex: string; readonly flags: string };

export type PluginRow = {
  readonly name: string;
  readonly title: string;
  readonly enablers: readonly Enabler[];
  readonly enable: string;
  readonly config: readonly string[];
  readonly entry: readonly string[];
  readonly production: readonly string[];
  readonly project: readonly string[] | null;
  readonly packageJsonPath: string | null;
  readonly rootOnly: boolean;
  readonly resolveConfig: boolean;
  readonly resolveFromAst: boolean;
  readonly resolve: boolean;
};

type KnipPlugin = Readonly<Record<string, unknown>>;

const DEPENDENCY_CHECK = '({ dependencies }) => hasDependency(dependencies, enablers)';
const OPTIONS_CHECK = 'options => hasDependency(options.dependencies, enablers)';

function enableOf(name: string, isEnabled: unknown): string {
  if (typeof isEnabled !== 'function') {
    return 'never';
  }
  const source = isEnabled.toString();
  return source === DEPENDENCY_CHECK || source === OPTIONS_CHECK ? 'dependencies' : name;
}

function enablersOf(value: unknown): Enabler[] {
  if (!Array.isArray(value)) {
    return [];
  }
  return value.map((enabler: unknown) =>
    enabler instanceof RegExp ? { regex: enabler.source, flags: enabler.flags } : String(enabler),
  );
}

function probedNames(isEnabled: unknown): string[] {
  const names: string[] = [];
  const dependencies = {
    has: (name: string) => {
      names.push(name);
      return false;
    },
    *[Symbol.iterator]() {},
  };
  if (typeof isEnabled === 'function') {
    Reflect.apply(isEnabled, undefined, [{ dependencies, manifest: {}, cwd: '', config: {} }]);
  }
  return names;
}

function dependencyEnablers(plugin: KnipPlugin): Enabler[] {
  const patterns = enablersOf(plugin['enablers']).filter((enabler) => typeof enabler !== 'string');
  return [...probedNames(plugin['isEnabled']), ...patterns];
}

function textsOf(value: unknown): string[] {
  return Array.isArray(value) ? value.map(String) : [];
}

function configOf(value: unknown): string[] {
  if (typeof value === 'function') {
    return ['<function>'];
  }
  return textsOf(value);
}

function packageJsonPathOf(value: unknown): string | null {
  if (typeof value === 'function') {
    return '<function>';
  }
  return typeof value === 'string' ? value : null;
}

function rowOf(name: string, plugin: KnipPlugin): PluginRow {
  const enable = enableOf(name, plugin['isEnabled']);
  return {
    name,
    title: String(plugin['title']),
    enablers:
      enable === 'dependencies' ? dependencyEnablers(plugin) : enablersOf(plugin['enablers']),
    enable,
    config: configOf(plugin['config']),
    entry: textsOf(plugin['entry']),
    production: textsOf(plugin['production']),
    project: Array.isArray(plugin['project']) ? textsOf(plugin['project']) : null,
    packageJsonPath: packageJsonPathOf(plugin['packageJsonPath']),
    rootOnly: plugin['isRootOnly'] === true,
    resolveConfig: typeof plugin['resolveConfig'] === 'function',
    resolveFromAst: typeof plugin['resolveFromAST'] === 'function',
    resolve: typeof plugin['resolve'] === 'function',
  };
}

export async function pluginTable(): Promise<PluginRow[]> {
  const knipMain = createRequire(import.meta.url).resolve('knip');
  const pluginsModule = pathToFileURL(
    path.join(path.dirname(knipMain), 'plugins', 'index.js'),
  ).href;
  const loaded: unknown = await import(pluginsModule);
  const plugins = isPlainObject(loaded) ? loaded['Plugins'] : undefined;
  if (!isPlainObject(plugins)) {
    throw new Error(`${pluginsModule} exports no Plugins table`);
  }
  return Object.entries(plugins).map(([name, plugin]) =>
    rowOf(name, isPlainObject(plugin) ? plugin : {}),
  );
}

export const PLUGIN_TABLE_FILE = path.resolve(
  import.meta.dirname,
  '../../engine/src/typescript/knip/plugins.json',
);

export function pluginTableText(rows: readonly PluginRow[]): string {
  return `[\n${rows.map((row) => JSON.stringify(row)).join(',\n')}\n]\n`;
}
