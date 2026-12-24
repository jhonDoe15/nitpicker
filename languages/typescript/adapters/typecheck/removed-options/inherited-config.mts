import path from 'node:path';
import { fieldsOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { ADDED_IN_7, REMOVED_IN_5_5 } from '../../../typescript-api/typescript7-options.mts';

type Fields = Readonly<Record<string, unknown>>;

const ADDED_NAMES = lowerCased(ADDED_IN_7);
const REJECTED_NAMES = lowerCased([...ADDED_IN_7, ...REMOVED_IN_5_5]);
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
const CONFIG_DIRECTORY = `\${configDir}`;

type Layer = { readonly config: Fields; readonly directory: string };

type ConfigText = (text: string, targetPath: string) => string;

export function forOlderCompilers(transform: ConfigText): ConfigText {
  return (text, targetPath) => {
    const written = transform(text, targetPath);
    const config = fieldsOf(parseJson(written));
    const accepted = withoutOptions(config, targetPath, ADDED_NAMES);
    return accepted === config ? written : `${JSON.stringify(accepted, null, 2)}\n`;
  };
}

export function withoutRejectedOptions(config: Fields, configPath: string): Fields {
  return withoutOptions(config, configPath, REJECTED_NAMES);
}

function lowerCased(names: readonly string[]): ReadonlySet<string> {
  return new Set(names.map((name) => name.toLowerCase()));
}

function withoutOptions(config: Fields, configPath: string, names: ReadonlySet<string>): Fields {
  const inherited = inheritedLayers(config, configPath, new Set([path.resolve(configPath)]));
  if (inherited === undefined) {
    return config;
  }
  const layers = [...inherited, { config, directory: path.dirname(configPath) }];
  const isDropped = (name: string): boolean => names.has(name.toLowerCase());
  if (!layers.some((layer) => Object.keys(optionsOf(layer.config)).some(isDropped))) {
    return config;
  }
  return flattened(config, inherited, isDropped);
}

function optionsOf(config: Fields): Fields {
  return fieldsOf(config['compilerOptions']);
}

function inheritedLayers(
  config: Fields,
  configPath: string,
  seen: ReadonlySet<string>,
): Layer[] | undefined {
  const layers: Layer[] = [];
  for (const name of extendedNames(config['extends'])) {
    const file = typeof name === 'string' ? extendedFile(name, configPath) : undefined;
    const parent = file === undefined || seen.has(file) ? undefined : readConfig(file);
    if (file === undefined || parent === undefined) {
      return undefined;
    }
    const above = inheritedLayers(parent, file, new Set([...seen, file]));
    if (above === undefined) {
      return undefined;
    }
    appendAll(layers, above);
    layers.push({ config: parent, directory: path.dirname(file) });
  }
  return layers;
}

function extendedNames(value: unknown): readonly unknown[] {
  if (value === undefined) {
    return [];
  }
  return Array.isArray(value) ? listOf(value) : [value];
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
  const read: { readonly config?: unknown; readonly error?: unknown } = ts.readConfigFile(
    file,
    (name) => ts.sys.readFile(name),
  );
  return read.error === undefined ? fieldsOf(read.config) : undefined;
}

function merge(layers: readonly Fields[]): Record<string, unknown> {
  return Object.fromEntries(layers.flatMap((fields) => Object.entries(fields)));
}

function flattened(
  config: Fields,
  inherited: readonly Layer[],
  isDropped: (name: string) => boolean,
): Fields {
  const effective = merge([
    ...inherited.map((layer) => optionsOf(layer.config)),
    optionsOf(config),
  ]);
  const withoutBaseUrl = effective['baseUrl'] === undefined || effective['baseUrl'] === null;
  const parents = inherited.map((layer) => rebased(layer, withoutBaseUrl));
  const merged = merge([...parents, config]);
  const options = merge([...parents.map(optionsOf), optionsOf(config)]);
  delete merged['extends'];
  if (Array.isArray(merged['files']) && merged['files'].length === 0) {
    merged['extends'] = [];
  }
  delete merged['references'];
  if (config['references'] !== undefined) {
    merged['references'] = config['references'];
  }
  return {
    ...merged,
    compilerOptions: Object.fromEntries(
      Object.entries(options).filter(([name]) => !isDropped(name)),
    ),
  };
}

function absolutePath(directory: string, value: unknown): unknown {
  return typeof value === 'string' && !value.startsWith(CONFIG_DIRECTORY)
    ? path.resolve(directory, value).replaceAll('\\', '/')
    : value;
}

function absoluteList(directory: string, value: unknown): unknown {
  return Array.isArray(value) ? value.map((entry) => absolutePath(directory, entry)) : value;
}

function rebased({ config, directory }: Layer, withoutBaseUrl: boolean): Fields {
  const options = optionsOf(config);
  const mappedOptions = Object.fromEntries(
    Object.entries(options).map(([name, value]) => {
      if (PATH_OPTIONS.has(name)) {
        return [name, absolutePath(directory, value)];
      }
      if (PATH_LIST_OPTIONS.has(name)) {
        return [name, absoluteList(directory, value)];
      }
      if (name === 'paths' && withoutBaseUrl) {
        const targets = Object.entries(fieldsOf(value)).map(
          ([pattern, entries]) => [pattern, absoluteList(directory, entries)] as const,
        );
        return [name, Object.fromEntries(targets)];
      }
      return [name, value];
    }),
  );
  return {
    ...config,
    ...Object.fromEntries(
      PATH_LISTS.filter((name) => Object.hasOwn(config, name)).map((name) => [
        name,
        absoluteList(directory, config[name]),
      ]),
    ),
    compilerOptions: mappedOptions,
  };
}
