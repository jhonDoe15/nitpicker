import path from 'node:path';
import { fieldsOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';
import { lazyTypeScriptApi } from '../../../typescript-api/lazy-typescript-api.mts';
import { olderOptions } from '../../../typescript-api/older-config/older-config.mts';
import { REMOVED_IN_5_5 } from '../../../typescript-api/typescript7-options.mts';

type Fields = Readonly<Record<string, unknown>>;

const REMOVED_NAMES = new Set(REMOVED_IN_5_5.map((name) => name.toLowerCase()));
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
const CONFIG_DIRECTORY = /^\$\{configDir\}/iu;

type Layer = { readonly config: Fields; readonly directory: string };

type Accepted = (options: Fields) => Fields;

type ConfigText = (text: string, targetPath: string) => string;

export function forOlderCompilers(transform: ConfigText): ConfigText {
  return (text, targetPath) => {
    const written = transform(text, targetPath);
    const config = fieldsOf(parseJson(written));
    const accepted = acceptedByOlderCompilers(config, targetPath);
    return accepted === config ? written : `${JSON.stringify(accepted, null, 2)}\n`;
  };
}

export function acceptedByOlderCompilers(config: Fields, configPath: string): Fields {
  return withAcceptedOptions(config, configPath, olderOptions);
}

export function withoutRejectedOptions(config: Fields, configPath: string): Fields {
  return withAcceptedOptions(config, configPath, (options) =>
    withoutRemovedOptions(olderOptions(options)),
  );
}

function withoutRemovedOptions(options: Fields): Fields {
  const entries = Object.entries(options);
  const kept = entries.filter(([name]) => !REMOVED_NAMES.has(name.toLowerCase()));
  return kept.length === entries.length ? options : Object.fromEntries(kept);
}

function withAcceptedOptions(config: Fields, configPath: string, accepted: Accepted): Fields {
  const inherited = inheritedLayers(config, configPath, new Set([path.resolve(configPath)]));
  if (inherited === undefined) {
    return config;
  }
  const layers = [...inherited, { config, directory: path.dirname(configPath) }];
  const isAccepted = layers.every((layer) => {
    const options = optionsOf(layer.config);
    return accepted(options) === options;
  });
  return isAccepted ? config : flattened(config, inherited, accepted);
}

export function writtenLibs(config: unknown, configPath: string): unknown {
  const own = fieldsOf(config);
  const inherited = inheritedLayers(own, configPath, new Set([path.resolve(configPath)])) ?? [];
  return [...inherited.map((layer) => layer.config), own]
    .map((layer) => optionsOf(layer)['lib'])
    .findLast((lib) => lib !== undefined);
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
    const added = layersThrough(name, configPath, seen);
    if (added === undefined) {
      return undefined;
    }
    appendAll(layers, added);
  }
  return layers;
}

function layersThrough(
  name: unknown,
  configPath: string,
  seen: ReadonlySet<string>,
): Layer[] | undefined {
  const file = typeof name === 'string' ? extendedFile(name, configPath) : undefined;
  const parent = file === undefined || seen.has(file) ? undefined : readConfig(file);
  if (file === undefined || parent === undefined) {
    return undefined;
  }
  const above = inheritedLayers(parent, file, new Set([...seen, file]));
  return above === undefined
    ? undefined
    : [...above, { config: parent, directory: path.dirname(file) }];
}

function extendedNames(value: unknown): readonly unknown[] {
  if (value === undefined) {
    return [];
  }
  return Array.isArray(value) ? listOf(value) : [value];
}

function extendedFile(name: string, configPath: string): string | undefined {
  const ts = lazyTypeScriptApi();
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
  const ts = lazyTypeScriptApi();
  const read: { readonly config?: unknown; readonly error?: unknown } = ts.readConfigFile(
    file,
    (name) => ts.sys.readFile(name),
  );
  return read.error === undefined ? fieldsOf(read.config) : undefined;
}

function merge(layers: readonly Fields[]): Record<string, unknown> {
  return Object.fromEntries(layers.flatMap((fields) => Object.entries(fields)));
}

function flattened(config: Fields, inherited: readonly Layer[], accepted: Accepted): Fields {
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
    compilerOptions: accepted(options),
  };
}

function absolutePath(directory: string, value: unknown): unknown {
  return typeof value === 'string' && !CONFIG_DIRECTORY.test(value)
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
