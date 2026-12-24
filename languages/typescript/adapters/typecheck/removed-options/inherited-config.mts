import path from 'node:path';
import { fieldsOf, listOf } from '../../../../../shared/values/readers.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';

type Fields = Readonly<Record<string, unknown>>;

export const REMOVED_IN_5_5 = [
  'charset',
  'importsNotUsedAsValues',
  'keyofStringsOnly',
  'noImplicitUseStrict',
  'noStrictGenericChecks',
  'out',
  'preserveValueImports',
  'suppressExcessPropertyErrors',
  'suppressImplicitAnyIndexErrors',
];
const UNKNOWN_NAMES = new Set(REMOVED_IN_5_5.map((name) => name.toLowerCase()));
const PATH_OPTIONS = new Set([
  'baseUrl',
  'declarationDir',
  'outDir',
  'outFile',
  'rootDir',
  'tsBuildInfoFile',
]);
const PATH_LIST_OPTIONS = new Set(['rootDirs', 'typeRoots']);
const PATH_LISTS = ['files', 'include', 'exclude'];
const CONFIG_DIRECTORY = '${configDir}';

type Layer = { readonly config: Fields; readonly directory: string };

export function withoutRemovedOptions(config: Fields, configPath: string): Fields {
  const inherited = inheritedLayers(config, configPath, new Set([path.resolve(configPath)]));
  if (inherited === undefined) {
    return config;
  }
  const layers = [...inherited, { config, directory: path.dirname(configPath) }];
  if (!layers.some((layer) => Object.keys(optionsOf(layer.config)).some(isUnknownName))) {
    return config;
  }
  return flattened(config, inherited, path.dirname(configPath));
}

function isUnknownName(name: string): boolean {
  return UNKNOWN_NAMES.has(name.toLowerCase());
}

function optionsOf(config: Fields): Fields {
  return fieldsOf(config['compilerOptions']);
}

function inheritedLayers(
  config: Fields,
  configPath: string,
  seen: ReadonlySet<string>,
): Layer[] | undefined {
  const value = config['extends'];
  const names = value === undefined ? [] : Array.isArray(value) ? listOf(value) : [value];
  const layers: Layer[] = [];
  for (const name of names) {
    const file = typeof name === 'string' ? extendedFile(name, configPath) : undefined;
    const parent = file === undefined || seen.has(file) ? undefined : readConfig(file);
    if (file === undefined || parent === undefined) {
      return undefined;
    }
    const above = inheritedLayers(parent, file, new Set([...seen, file]));
    if (above === undefined) {
      return undefined;
    }
    layers.push(...above, { config: parent, directory: path.dirname(file) });
  }
  return layers;
}

function extendedFile(name: string, configPath: string): string | undefined {
  const ts = typescriptApi();
  const read: string[] = [];
  const host = {
    ...ts.sys,
    readDirectory: (): string[] => [],
    readFile: (file: string): string | undefined => {
      read.push(file);
      return ts.sys.readFile(file);
    },
  };
  ts.parseJsonConfigFileContent(
    { extends: name, files: [] },
    host,
    path.dirname(configPath),
    undefined,
    configPath,
  );
  return read.find((file) => path.basename(file) !== 'package.json');
}

function readConfig(file: string): Fields | undefined {
  const ts = typescriptApi();
  const { config, error } = ts.readConfigFile(file, (name) => ts.sys.readFile(name));
  return error === undefined ? fieldsOf(config) : undefined;
}

function flattened(config: Fields, inherited: readonly Layer[], directory: string): Fields {
  const parents = inherited.map(rebased);
  const merged = Object.assign({}, ...parents, config) as Record<string, unknown>;
  const options = Object.assign({}, ...parents.map(optionsOf), optionsOf(config)) as Fields;
  delete merged['extends'];
  delete merged['references'];
  if (config['references'] !== undefined) {
    merged['references'] = config['references'];
  }
  return {
    ...merged,
    compilerOptions: Object.fromEntries(
      Object.entries(options).filter(([name]) => !isUnknownName(name)),
    ),
  };
}

function rebased({ config, directory }: Layer): Fields {
  const absolute = (value: unknown): unknown =>
    typeof value === 'string' && !value.startsWith(CONFIG_DIRECTORY)
      ? path.resolve(directory, value).replaceAll('\\', '/')
      : value;
  const list = (value: unknown): unknown => (Array.isArray(value) ? value.map(absolute) : value);
  const options = optionsOf(config);
  const pathsBase = options['baseUrl'] === undefined;
  const mappedOptions = Object.fromEntries(
    Object.entries(options).map(([name, value]) => {
      if (PATH_OPTIONS.has(name)) {
        return [name, absolute(value)];
      }
      if (PATH_LIST_OPTIONS.has(name)) {
        return [name, list(value)];
      }
      if (name === 'paths' && pathsBase) {
        const targets = Object.entries(fieldsOf(value)).map(
          ([pattern, entries]) => [pattern, list(entries)] as const,
        );
        return [name, Object.fromEntries(targets)];
      }
      return [name, value];
    }),
  );
  return {
    ...config,
    ...Object.fromEntries(
      PATH_LISTS.filter((name) => config[name] !== undefined).map((name) => [
        name,
        list(config[name]),
      ]),
    ),
    compilerOptions: mappedOptions,
  };
}
