import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { isDeepStrictEqual } from 'node:util';
import { fieldOf, fieldsOf, listOf } from '../../../../../shared/values/readers.mts';

type CruiseOptions = Record<string, unknown>;

/** The tsconfig path mapping the engine was given, and what the resolver has to look like for its answers to hold. */
export type BareNames = {
  readonly configFile: string | undefined;
  readonly baseUrl: string | undefined;
  readonly entries: readonly unknown[];
};

const MODULE_FOLDERS = ['node_modules', 'node_modules/@types'];
const RESOLVE_PLUGIN = 'TsconfigPathsPlugin';

const cruiserRequire = createRequire(fileURLToPath(import.meta.resolve('dependency-cruiser')));
const pluginRequire = createRequire(cruiserRequire.resolve('tsconfig-paths-webpack-plugin'));
const tsconfigPaths: unknown = pluginRequire('tsconfig-paths');
const mappingEntries: unknown = pluginRequire('tsconfig-paths/lib/mapping-entry');

type Call = (...parameters: unknown[]) => unknown;

function callable(value: unknown): value is Call {
  return typeof value === 'function';
}

function call(module: unknown, name: string, ...parameters: unknown[]): unknown {
  const member = fieldOf(module, name);
  if (!callable(member)) {
    throw new TypeError(`tsconfig-paths has no ${name} function`);
  }
  return member(...parameters);
}

function configFileOf(options: CruiseOptions): string | undefined {
  const own = fieldOf(options['tsConfig'], 'fileName');
  const fromRules = fieldOf(
    fieldOf(fieldOf(options['ruleSet'], 'options'), 'tsConfig'),
    'fileName',
  );
  const fileName = own ?? fromRules;
  return typeof fileName === 'string' ? fileName : undefined;
}

/**
 * The mapping tsconfig-paths-webpack-plugin builds for dependency-cruiser's tsconfig: its `paths`, made absolute
 * against the base the plugin uses, plus the match-all entry tsconfig-paths adds. `undefined` when the tsconfig does
 * not load, so the engine resolves relative names only.
 */
export function bareNamesFor(options: CruiseOptions): BareNames | undefined {
  const configFile = configFileOf(options);
  if (configFile === undefined) {
    return { configFile, baseUrl: undefined, entries: [] };
  }
  const loaded = call(tsconfigPaths, 'loadConfig', configFile);
  if (fieldOf(loaded, 'resultType') !== 'success') {
    return undefined;
  }
  const declaredBase = fieldOf(loaded, 'baseUrl');
  const loadedBase = fieldOf(loaded, 'absoluteBaseUrl');
  const baseUrl =
    typeof declaredBase === 'string' && declaredBase.length > 0 && typeof loadedBase === 'string'
      ? loadedBase
      : path.resolve('./');
  const entries = listOf(
    call(mappingEntries, 'getAbsoluteMappingEntries', baseUrl, fieldOf(loaded, 'paths'), true),
  );
  return { configFile, baseUrl, entries };
}

function isEmpty(value: unknown): boolean {
  return (
    value === undefined ||
    (Array.isArray(value) && value.length === 0) ||
    (value instanceof Object && !Array.isArray(value) && hasNoKeys(value))
  );
}

function hasNoKeys(value: unknown): boolean {
  return Object.keys(fieldsOf(value)).length === 0;
}

function noTsconfig(options: CruiseOptions): boolean {
  return options['tsconfig'] === undefined || options['tsconfig'] === false;
}

function lookupFolders(options: CruiseOptions): boolean {
  return (
    isDeepStrictEqual(options['modules'], MODULE_FOLDERS) &&
    isDeepStrictEqual(options['exportsFields'], []) &&
    options['mainFields'] === undefined &&
    options['descriptionFiles'] === undefined &&
    isEmpty(options['roots']) &&
    isEmpty(options['fallback'])
  );
}

function lookupSwitches(options: CruiseOptions): boolean {
  return (
    options['preferRelative'] !== true &&
    options['preferAbsolute'] !== true &&
    options['resolveToContext'] !== true &&
    noTsconfig(options) &&
    options['byDependency'] === undefined &&
    options['pnpApi'] === undefined &&
    process.versions['pnp'] === undefined
  );
}

function lookupLikeEngine(options: CruiseOptions): boolean {
  return lookupFolders(options) && lookupSwitches(options);
}

function pluginLikeEngine(plugin: unknown, options: CruiseOptions, names: BareNames): boolean {
  return (
    plugin instanceof Object &&
    plugin.constructor.name === RESOLVE_PLUGIN &&
    fieldOf(plugin, 'absoluteBaseUrl') === names.baseUrl &&
    isDeepStrictEqual(fieldOf(plugin, 'extensions'), options['extensions']) &&
    hasNoKeys(fieldOf(plugin, 'referenceMatchMap'))
  );
}

function isTsconfigPathsPlugin(plugin: unknown): boolean {
  return plugin instanceof Object && plugin.constructor.name === RESOLVE_PLUGIN;
}

function noExtraResolution(options: CruiseOptions): boolean {
  return ['alias', 'aliasFields', 'extensionAlias', 'restrictions'].every(
    (name) => Object.keys(fieldsOf(options[name])).length === 0,
  );
}

function indexMainFiles(options: CruiseOptions): boolean {
  return (
    options['mainFiles'] === undefined || isDeepStrictEqual(listOf(options['mainFiles']), ['index'])
  );
}

function plainFileOptions(options: CruiseOptions): boolean {
  return (
    noExtraResolution(options) &&
    indexMainFiles(options) &&
    noTsconfig(options) &&
    options['byDependency'] === undefined &&
    options['mainFields'] === undefined &&
    options['descriptionFiles'] === undefined &&
    !options['enforceExtension'] &&
    !options['fullySpecified']
  );
}

export function resolvesPlainFiles(options: CruiseOptions): boolean {
  return plainFileOptions(options) && listOf(options['plugins']).every(isTsconfigPathsPlugin);
}

/** Whether enhanced-resolve, as these options configure it, looks bare names up the way the engine did. */
export function bareLookupLikeEngine(
  options: CruiseOptions,
  names: BareNames | undefined,
): boolean {
  if (names === undefined || !lookupLikeEngine(options)) {
    return false;
  }
  const plugins = listOf(options['plugins']);
  if (names.configFile === undefined) {
    return plugins.length === 0;
  }
  const [plugin] = plugins;
  return (
    plugins.length === 1 &&
    options['tsConfig'] === names.configFile &&
    pluginLikeEngine(plugin, options, names)
  );
}
