import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { isDeepStrictEqual } from 'node:util';
import { fieldOf, fieldsOf, listOf } from '../../../../../shared/values/readers.mts';
import { type BareNames, bareLookupLikeEngine, bareNamesFor } from './bare-names.mts';
import {
  type EngineExtraction,
  type ExtractedDependency,
  type KeptDependency,
  engineExtraction,
} from './engine-dependencies.mts';

type CruiseOptions = Record<string, unknown>;
type Gather = (fileAndDirectoryArray: unknown, options: CruiseOptions) => string[];
type Extract = (options: CruiseOptions, fileName: string, transpileOptions: unknown) => unknown[];

const ENGINE_EXTENSIONS = new Set(['.ts', '.tsx', '.mts', '.cts', '.js', '.mjs', '.cjs']);
const MODULE_SYSTEMS = ['es6', 'cjs', 'tsd', 'amd'];
const ES_NEXT_MODULE = 99;

const ELISION_OPTIONS = [
  'jsx',
  'jsxFactory',
  'jsxFragmentFactory',
  'reactNamespace',
  'verbatimModuleSyntax',
  'preserveValueImports',
  'importsNotUsedAsValues',
  'experimentalDecorators',
  'emitDecoratorMetadata',
];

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
const extracted = new Map<string, EngineExtraction>();
const resolvedByDirectory = new Map<string, string>();
const missingByDirectory = new Set<string>();

const resolution: { extensions: readonly string[]; bare: BareNames | undefined } = {
  extensions: scannableExtensions,
  bare: undefined,
};

const RESOLVE_PLUGIN = 'TsconfigPathsPlugin';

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

export function transpilesLikeEngine(transpileOptions: unknown): boolean {
  const babel = fieldOf(transpileOptions, 'babelConfig');
  const compilerOptions = fieldOf(fieldOf(transpileOptions, 'tsConfig'), 'options');

  return (
    Object.keys(fieldsOf(babel)).length === 0 &&
    fieldOf(compilerOptions, 'module') === ES_NEXT_MODULE &&
    ELISION_OPTIONS.every((option) => fieldOf(compilerOptions, option) === undefined)
  );
}

function resolveExtensionsOf(options: CruiseOptions): readonly string[] {
  const configured = listOf(fieldOf(options['enhancedResolveOptions'], 'extensions'));

  return configured.length > 0 ? stringExtensions(configured) : scannableExtensions;
}

function isTsconfigPathsPlugin(plugin: unknown): boolean {
  return plugin instanceof Object && plugin.constructor.name === RESOLVE_PLUGIN;
}

function resolvesPlainFiles(options: CruiseOptions): boolean {
  const mainFiles = listOf(options['mainFiles']);

  return (
    ['alias', 'aliasFields', 'extensionAlias', 'restrictions'].every(
      (name) => Object.keys(fieldsOf(options[name])).length === 0,
    ) &&
    (options['mainFiles'] === undefined || isDeepStrictEqual(mainFiles, ['index'])) &&
    (options['tsconfig'] === undefined || options['tsconfig'] === false) &&
    options['byDependency'] === undefined &&
    options['mainFields'] === undefined &&
    options['descriptionFiles'] === undefined &&
    !options['enforceExtension'] &&
    !options['fullySpecified']
  );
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
    resolvesPlainFiles(options) &&
    listOf(options['plugins']).every(isTsconfigPathsPlugin)
  );
}

type Resolve = (
  moduleName: string,
  fileDirectory: string,
  resolveOptions: CruiseOptions,
  cachingContext?: string,
) => string;

export type EngineAnswer = { readonly resolved: string } | { readonly missing: true } | undefined;

export type EngineQuestion = {
  readonly moduleName: string;
  readonly fileDirectory: string;
  readonly resolveOptions: CruiseOptions;
  readonly cachingContext?: string;
};

export function engineAnswer(question: EngineQuestion): EngineAnswer {
  const { moduleName, fileDirectory, resolveOptions, cachingContext } = question;

  const usable =
    resolvesLikeEngine(resolveOptions, cachingContext) &&
    (isRelative(moduleName) || bareLookupLikeEngine(resolveOptions, resolution.bare));

  if (!usable) {
    return undefined;
  }

  const key = `${path.resolve(fileDirectory)}\0${moduleName}`;

  if (missingByDirectory.has(key)) {
    return { missing: true };
  }

  const resolved = resolvedByDirectory.get(key);

  return resolved === undefined ? undefined : { resolved };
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
  extraction: EngineExtraction,
  baseDirectory: string,
): void {
  extracted.set(file, extraction);
  const directory = path.dirname(path.resolve(baseDirectory, file));

  for (const [specifier, resolved] of extraction.resolved) {
    resolvedByDirectory.set(`${directory}\0${specifier}`, resolved);
  }

  for (const specifier of extraction.missing) {
    missingByDirectory.add(`${directory}\0${specifier}`);
  }
}

function baseDirectoryOf(options: CruiseOptions): string {
  const baseDir = options['baseDir'];

  return typeof baseDir === 'string' ? baseDir : process.cwd();
}

export function extractWithEngine(
  sources: readonly string[],
  options: CruiseOptions,
  extract: typeof engineExtraction = engineExtraction,
): void {
  const baseDirectory = baseDirectoryOf(options);
  const extensions = resolveExtensionsOf(options);
  const bare = bareNamesFor(options);

  const found = extract(
    {
      baseDirectory,
      files: sources.filter((file) => isEngineFile(file) && !extracted.has(file)),
      extensions,
      ...(bare === undefined ? {} : { paths: bare.entries }),
    },
    process.env,
  );

  resolution.extensions = extensions;
  resolution.bare = bare;

  for (const [file, extraction] of found) {
    rememberExtraction(file, extraction, baseDirectory);
  }
}

export function forgetEngineExtraction(): void {
  extracted.clear();
  resolvedByDirectory.clear();
  missingByDirectory.clear();
}

export function withEngineSources(
  gather: Gather,
  extract: typeof engineExtraction = engineExtraction,
): Gather {
  return (fileAndDirectoryArray, options) => {
    const sources = gather(fileAndDirectoryArray, options);
    forgetEngineExtraction();

    if (readsLikeEngine(options)) {
      extractWithEngine(sources, options, extract);
    }

    return sources;
  };
}

export function engineFile(
  options: CruiseOptions,
  fileName: string,
  transpileOptions: unknown,
): EngineExtraction | undefined {
  const found = extracted.get(fileName);

  return found !== undefined && readsLikeEngine(options) && transpilesLikeEngine(transpileOptions)
    ? found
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
