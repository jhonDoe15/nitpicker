import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { isDeepStrictEqual } from 'node:util';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import {
  type BareNames,
  bareLookupLikeEngine,
  bareNamesFor,
  resolvesPlainFiles,
} from './bare-names.mts';
import {
  type EngineExtraction,
  type ExtractedDependency,
  type KeptDependency,
  engineExtraction,
} from './engine-dependencies.mts';
import { memoized } from '../../../../../shared/values/caching/memoized.mts';
import { transpileProfile } from './transpile/transpile-profile.mts';

type CruiseOptions = Record<string, unknown>;
type Gather = (fileAndDirectoryArray: unknown, options: CruiseOptions) => string[];
type Extract = (options: CruiseOptions, fileName: string, transpileOptions: unknown) => unknown[];

const ENGINE_EXTENSIONS = new Set(['.ts', '.tsx', '.mts', '.cts', '.js', '.mjs', '.cjs']);
const MODULE_SYSTEMS = ['es6', 'cjs', 'tsd', 'amd'];
const extractionMetadata = pathToFileURL(
  path.resolve(
    path.dirname(fileURLToPath(import.meta.resolve('dependency-cruiser'))),
    '../extract/transpile/meta.mjs',
  ),
);

const metadata: unknown = await import(extractionMetadata.href);

function stringExtensions(value: unknown): string[] {
  return listOf(value).filter((extension): extension is string => typeof extension === 'string');
}

export const scannableExtensions = stringExtensions(fieldOf(metadata, 'scannableExtensions'));
type Remembered = { readonly extraction: EngineExtraction; readonly profile: string | undefined };

const MISSING: EngineAnswer = { missing: true };
const extracted = new Map<string, Remembered>();
const answersByDirectory = new Map<string, Map<string, EngineAnswer>>();

export type EngineAnswer = { readonly resolved: string } | { readonly missing: true } | undefined;

type Usable = { readonly relative: boolean; readonly bare: boolean };

const resolution: {
  extensions: readonly string[];
  bare: BareNames | undefined;
  usable: WeakMap<CruiseOptions, Usable>;
} = {
  extensions: scannableExtensions,
  bare: undefined,
  usable: new WeakMap(),
};

function isEngineFile(fileName: string): boolean {
  return ENGINE_EXTENSIONS.has(path.extname(fileName)) && !/\.d\.[mc]?ts$/u.test(fileName);
}

export function readsLikeEngine(options: CruiseOptions): boolean {
  const systems = listOf(options['moduleSystems']);

  return (
    listOf(options['exoticRequireStrings']).length === 0 &&
    options['detectJSDocImports'] !== true &&
    options['detectProcessBuiltinModuleCalls'] !== true &&
    MODULE_SYSTEMS.every((system) => systems.includes(system))
  );
}

function resolveExtensionsOf(options: CruiseOptions): readonly string[] {
  const configured = listOf(fieldOf(options['enhancedResolveOptions'], 'extensions'));

  return configured.length > 0 ? stringExtensions(configured) : scannableExtensions;
}

function isRelative(moduleName: string): boolean {
  return moduleName.startsWith('./') || moduleName.startsWith('../');
}

/** Whether enhanced-resolve, as configured by these options, resolves a relative name the way the engine does. */
export function resolvesLikeEngine(options: CruiseOptions, cachingContext: unknown): boolean {
  return (
    path.sep === '/' &&
    (cachingContext === undefined || cachingContext === 'cruise') &&
    options['symlinks'] === false &&
    isDeepStrictEqual(options['extensions'], resolution.extensions) &&
    resolvesPlainFiles(options)
  );
}

type Resolve = (
  moduleName: string,
  fileDirectory: string,
  resolveOptions: CruiseOptions,
  cachingContext?: string,
) => string;

export type EngineQuestion = {
  readonly moduleName: string;
  readonly fileDirectory: string;
  readonly resolveOptions: CruiseOptions;
  readonly cachingContext?: string;
};

function usableFor(options: CruiseOptions, cachingContext: unknown): Usable {
  const known = resolution.usable.get(options);
  if (known !== undefined && cachingContext === undefined) {
    return known;
  }
  const relative = resolvesLikeEngine(options, cachingContext);
  const usable = { relative, bare: relative && bareLookupLikeEngine(options, resolution.bare) };
  if (cachingContext === undefined) {
    resolution.usable.set(options, usable);
  }
  return usable;
}

export function engineAnswer(question: EngineQuestion): EngineAnswer {
  extractPending(undefined);
  const { moduleName, fileDirectory, resolveOptions, cachingContext } = question;
  const { relative, bare } = usableFor(resolveOptions, cachingContext);

  return (isRelative(moduleName) ? relative : bare)
    ? answersByDirectory.get(path.resolve(fileDirectory))?.get(moduleName)
    : undefined;
}

export function withEngineResolve(resolve: Resolve): Resolve {
  return (...argumentsForResolve) => {
    const [moduleName, fileDirectory, resolveOptions, cachingContext] = argumentsForResolve;

    const answer = engineAnswer({
      moduleName,
      fileDirectory,
      resolveOptions,
      ...(cachingContext === undefined ? {} : { cachingContext }),
    });

    if (answer !== undefined && 'missing' in answer) {
      throw new Error(`Can't resolve '${moduleName}' in '${fileDirectory}'`);
    }

    return answer?.resolved ?? resolve(...argumentsForResolve);
  };
}

function rememberExtraction(
  file: string,
  { extraction, profile }: Remembered,
  baseDirectory: string,
): void {
  extracted.set(file, { extraction, profile });
  const directory = path.dirname(path.resolve(baseDirectory, file));
  const answers = answersByDirectory.get(directory) ?? new Map<string, EngineAnswer>();
  answersByDirectory.set(directory, answers);

  for (const [specifier, resolved] of extraction.resolved) {
    answers.set(specifier, { resolved });
  }

  for (const specifier of extraction.missing) {
    answers.set(specifier, MISSING);
  }
}

function baseDirectoryOf(options: CruiseOptions): string {
  const baseDir = options['baseDir'];

  return typeof baseDir === 'string' ? baseDir : process.cwd();
}

export type EngineBatch = {
  readonly sources: readonly string[];
  readonly options: CruiseOptions;
  readonly transpileOptions?: unknown;
};

export function extractWithEngine(
  { sources, options, transpileOptions }: EngineBatch,
  extract: typeof engineExtraction = engineExtraction,
): void {
  const baseDirectory = baseDirectoryOf(options);
  const extensions = resolveExtensionsOf(options);
  const bare = bareNamesFor(options);
  const profile = transpileOptions === undefined ? '' : transpileProfile(transpileOptions);

  const found = extract(
    {
      baseDirectory,
      files: sources.filter((file) => isEngineFile(file) && !extracted.has(file)),
      extensions,
      transpile: profile ?? '',
      ...(bare === undefined ? {} : { paths: bare.entries }),
    },
    process.env,
  );

  resolution.extensions = extensions;
  resolution.bare = bare;
  resolution.usable = new WeakMap();

  for (const [file, extraction] of found) {
    rememberExtraction(file, { extraction, profile }, baseDirectory);
  }
}

const profileOf = memoized(transpileProfile);

const pending: { batch: EngineBatch | undefined; extract: typeof engineExtraction } = {
  batch: undefined,
  extract: engineExtraction,
};

function extractPending(transpileOptions: unknown): void {
  const { batch, extract } = pending;
  pending.batch = undefined;

  if (batch !== undefined) {
    extractWithEngine({ ...batch, transpileOptions }, extract);
  }
}

export function forgetEngineExtraction(): void {
  pending.batch = undefined;
  extracted.clear();
  answersByDirectory.clear();
}

export function withEngineSources(
  gather: Gather,
  extract: typeof engineExtraction = engineExtraction,
): Gather {
  return (fileAndDirectoryArray, options) => {
    const sources = gather(fileAndDirectoryArray, options);
    forgetEngineExtraction();

    if (readsLikeEngine(options)) {
      pending.batch = { sources, options };
      pending.extract = extract;
    }

    return sources;
  };
}

export function engineFile(
  options: CruiseOptions,
  fileName: string,
  transpileOptions: unknown,
): EngineExtraction | undefined {
  extractPending(transpileOptions);
  const found = extracted.get(fileName);
  const profile = profileOf(transpileOptions);

  return found !== undefined &&
    readsLikeEngine(options) &&
    profile !== undefined &&
    found.profile === profile
    ? found.extraction
    : undefined;
}

function copyOf(dependency: ExtractedDependency): ExtractedDependency {
  return { ...dependency, dependencyTypes: [...dependency.dependencyTypes] };
}

export function withEngineTypeScriptExtract(extract: Extract): Extract {
  return (options, fileName, transpileOptions) => {
    const found = engineFile(options, fileName, transpileOptions);

    if (found === undefined) {
      return extract(options, fileName, transpileOptions);
    }

    const systems = listOf(options['moduleSystems']);

    return found.dependencies
      .filter((dependency) => systems.includes(dependency.moduleSystem))
      .map(copyOf);
  };
}

export function withEngineJavaScriptExtract(extract: Extract): Extract {
  return (options, fileName, transpileOptions) => {
    const found =
      options['tsPreCompilationDeps'] === 'specify'
        ? engineFile(options, fileName, transpileOptions)
        : undefined;

    return found === undefined
      ? extract(options, fileName, transpileOptions)
      : found.kept.map((kept): KeptDependency => ({ ...kept }));
  };
}
