import path from 'node:path';
import { isDeepStrictEqual } from 'node:util';
import { fieldOf, fieldsOf, listOf } from '../../../../../shared/values/readers.mts';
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

const { scannableExtensions } = (await import(
  new URL('../extract/transpile/meta.mjs', import.meta.resolve('dependency-cruiser')).href
)) as { scannableExtensions: readonly string[] };

const extracted = new Map<string, EngineExtraction>();
// Relative module names the engine resolved, keyed by the directory of the file and the name, with the extension
// list the engine used: dependency-cruiser's own options must match it before an answer is used.
const resolvedByDirectory = new Map<string, string>();
let resolvedExtensions: readonly string[] = [];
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
  return configured.length > 0
    ? configured.filter((extension): extension is string => typeof extension === 'string')
    : scannableExtensions;
}

function isTsconfigPathsPlugin(plugin: unknown): boolean {
  return plugin instanceof Object && plugin.constructor.name === RESOLVE_PLUGIN;
}

function isEmpty(value: unknown): boolean {
  return value === undefined || value === null || Object.keys(fieldsOf(value)).length === 0;
}

/** Whether enhanced-resolve, as configured by these options, resolves a relative name the way the engine does. */
export function resolvesLikeEngine(options: CruiseOptions, cachingContext: unknown): boolean {
  const mainFiles = listOf(options['mainFiles']);
  return (
    path.sep === '/' &&
    (cachingContext === undefined || cachingContext === 'cruise') &&
    options['symlinks'] === false &&
    isDeepStrictEqual(options['extensions'], resolvedExtensions) &&
    ['alias', 'aliasFields', 'extensionAlias', 'restrictions'].every((name) => isEmpty(options[name])) &&
    (mainFiles.length === 0 || isDeepStrictEqual(mainFiles, ['index'])) &&
    !options['enforceExtension'] &&
    !options['fullySpecified'] &&
    listOf(options['plugins']).every(isTsconfigPathsPlugin)
  );
}

type Resolve = (
  moduleName: string,
  fileDirectory: string,
  resolveOptions: CruiseOptions,
  cachingContext?: string,
) => string;

export function withEngineResolve(resolve: Resolve): Resolve {
  return (moduleName, fileDirectory, resolveOptions, cachingContext) => {
    const answer = resolvesLikeEngine(resolveOptions, cachingContext)
      ? resolvedByDirectory.get(`${path.resolve(fileDirectory)}\0${moduleName}`)
      : undefined;
    return answer ?? resolve(moduleName, fileDirectory, resolveOptions, cachingContext);
  };
}

export function withEngineSources(gather: Gather): Gather {
  return (fileAndDirectoryArray, options) => {
    const sources = gather(fileAndDirectoryArray, options);
    extracted.clear();
    resolvedByDirectory.clear();
    if (readsLikeEngine(options)) {
      const baseDir = options['baseDir'];
      const baseDirectory = typeof baseDir === 'string' ? baseDir : process.cwd();
      const extensions = resolveExtensionsOf(options);
      const found = engineExtraction(
        { baseDirectory, files: sources.filter(isEngineFile), extensions },
        process.env,
      );
      resolvedExtensions = extensions;
      for (const [file, extraction] of found) {
        extracted.set(file, extraction);
        const directory = path.dirname(path.resolve(baseDirectory, file));
        for (const [specifier, resolved] of extraction.resolved) {
          resolvedByDirectory.set(`${directory}\0${specifier}`, resolved);
        }
      }
    }
    return sources;
  };
}

function engineFile(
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
