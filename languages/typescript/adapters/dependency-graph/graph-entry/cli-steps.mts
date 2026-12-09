import path from 'node:path';
import { isPlainObject } from '../../../../../shared/values/readers.mts';
import { type Cruiser, call } from './cruiser-source.mts';

export type GraphRequest = {
  readonly cruiser: string;
  readonly patterns: readonly string[];
  readonly config: string;
  readonly exclude?: string | undefined;
  readonly includeOnly?: string | undefined;
};

export type Options = Record<string, unknown>;

export type CliSettings = {
  readonly options: Options;
  readonly resolveOptions: unknown;
  readonly transpileOptions: { readonly tsConfig: unknown; readonly babelConfig: unknown };
};

const FOCUS_DEPTH = 1;

function commanderOptions(request: GraphRequest): Options {
  return {
    config: request.config,
    outputType: 'json',
    metrics: false,
    outputTo: '-',
    focusDepth: FOCUS_DEPTH,
    ...(request.includeOnly === undefined ? {} : { includeOnly: request.includeOnly }),
    ...(request.exclude === undefined ? {} : { exclude: request.exclude }),
  };
}

export function property(value: unknown, key: string): unknown {
  return value === undefined || value === null ? undefined : Reflect.get(Object(value), key);
}

function ruleSetOption(options: Options, name: string): unknown {
  return property(property(property(options, 'ruleSet'), 'options'), name);
}

export function present(value: unknown): boolean {
  return Boolean(value);
}

async function withKnownViolations(options: Options, cruiser: Cruiser): Promise<Options> {
  const file = options['knownViolationsFile'];
  if (!present(file)) {
    return options;
  }
  const extract = await cruiser.exported('config-utl/extract-known-violations.mjs');
  const knownViolations = await call(extract, [file]);
  const cloned = structuredClone(options);
  call(await cruiser.exported('utl/object-util.mjs', 'set'), [
    cloned,
    'ruleSet.options.knownViolations',
    knownViolations,
  ]);
  return cloned;
}

function joined(baseDir: unknown, pattern: string): unknown {
  return Reflect.apply(path.join, path, [baseDir, pattern]);
}

async function assertInputsExist(patterns: readonly string[], options: Options, cruiser: Cruiser) {
  const assertExists = await cruiser.exported('cli/utl/assert-file-existence.mjs');
  const scan = property(cruiser.dependency('picomatch'), 'scan');
  const baseDir = ruleSetOption(options, 'baseDir');
  for (const pattern of patterns) {
    if (property(call(scan, [pattern]), 'isGlob') !== true) {
      call(assertExists, [present(baseDir) ? joined(baseDir, pattern) : pattern]);
    }
  }
}

async function webpackResolveOptions(options: Options, cruiser: Cruiser): Promise<unknown> {
  const webpack = ruleSetOption(options, 'webpackConfig');
  const fileName = property(webpack, 'fileName');
  if (!present(fileName)) {
    return {};
  }
  const extract = await cruiser.exported('config-utl/extract-webpack-resolve-config.mjs');
  return call(extract, [
    fileName,
    property(webpack, 'env') ?? null,
    property(webpack, 'arguments') ?? null,
  ]);
}

async function configOptions(options: Options, cruiser: Cruiser, kind: string): Promise<unknown> {
  const fileName = property(ruleSetOption(options, `${kind}Config`), 'fileName');
  if (!present(fileName)) {
    return {};
  }
  const flavour = kind === 'ts' ? 'ts' : 'babel';
  return call(await cruiser.exported(`config-utl/extract-${flavour}-config.mjs`), [fileName]);
}

export async function cliSettings(request: GraphRequest, cruiser: Cruiser): Promise<CliSettings> {
  const normalize = await cruiser.exported('cli/normalize-cli-options.mjs');
  const normalized = await call(normalize, [commanderOptions(request)]);
  const options = await withKnownViolations(isPlainObject(normalized) ? normalized : {}, cruiser);
  await assertInputsExist(request.patterns, options, cruiser);
  const [resolveOptions, tsConfig, babelConfig] = await Promise.all([
    webpackResolveOptions(options, cruiser),
    configOptions(options, cruiser, 'ts'),
    configOptions(options, cruiser, 'babel'),
  ]);
  return { options, resolveOptions, transpileOptions: { tsConfig, babelConfig } };
}
