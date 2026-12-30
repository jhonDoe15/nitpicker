import { fieldOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import { isolatedExtract } from '../cruiser-hooks/extract-dependencies.mts';
import { ENGINE_SWITCH } from '../engine-extract/engine-dependencies.mts';
import {
  engineAnswer,
  engineFile,
  extractWithEngine,
  forgetEngineExtraction,
  readsLikeEngine,
  scannableExtensions,
} from '../engine-extract/engine-hooks.mts';
import { plainSources } from '../engine-sources/gather-sources.mts';
import { STDERR_OUTPUT } from '../shared-graph/cruiser-process.mts';
import { patternTest } from './dependency-types.mts';
import {
  type Dependency,
  type EngineAccess,
  type FileRequest,
  type Lookups,
  type OptionFields,
  type ResolveDependency,
  engineDependencies,
  followableExtensions,
  relativeTo,
} from './file-dependencies.mts';
import { manifestCache } from './manifests.mts';
import { type Module, completed, withoutExcludedDynamic } from './completion/module-completion.mts';

type CruiserInputs = [
  fileAndDirectoryArray: unknown,
  cruiseOptions: OptionFields,
  resolveOptions: OptionFields,
  transpileOptions: unknown,
];

export type CruiserExtract = (...inputs: CruiserInputs) => unknown[];

export type CruiserParts = {
  readonly gather: (fileAndDirectoryArray: unknown, options: OptionFields) => unknown[];
  readonly getDependencies: (fileName: string, ...options: unknown[]) => unknown[];
  readonly resolve: ResolveDependency;
  readonly clearCaches: () => void;
  readonly environment: Readonly<Record<string, string | undefined>>;
  readonly plugAndPlay: boolean;
};

export type EngineHooks = EngineAccess & {
  readonly extract: typeof extractWithEngine;
  readonly sources: typeof plainSources;
};

const ENGINE_HOOKS: EngineHooks = {
  file: engineFile,
  answer: engineAnswer,
  extract: extractWithEngine,
  sources: plainSources,
};

type Walk = {
  readonly cruiseOptions: OptionFields;
  readonly resolveOptions: OptionFields;
  readonly transpileOptions: unknown;
  readonly parts: CruiserParts;
  readonly lookups: Lookups;
  readonly skipped: Map<string, string>;
  readonly engine: EngineHooks;
};

type Attempt = { readonly found: Dependency[] | undefined } | { readonly failure: unknown };

function isPatternOption(option: unknown): boolean {
  const pattern = fieldOf(option, 'path');

  return pattern === undefined || typeof pattern === 'string';
}

function walksWholeGraph(cruiseOptions: OptionFields): boolean {
  const maxDepth = cruiseOptions['maxDepth'];

  return maxDepth === undefined || (typeof maxDepth === 'number' && maxDepth <= 0);
}

function coversCruiseOptions(cruiseOptions: OptionFields): boolean {
  return (
    typeof cruiseOptions['baseDir'] === 'string' &&
    walksWholeGraph(cruiseOptions) &&
    !cruiseOptions['experimentalStats'] &&
    cruiseOptions['tsPreCompilationDeps'] === 'specify' &&
    listOf(cruiseOptions['extraExtensionsToScan']).length === 0 &&
    ['exclude', 'includeOnly', 'doNotFollow'].every((name) =>
      isPatternOption(cruiseOptions[name]),
    ) &&
    readsLikeEngine(cruiseOptions)
  );
}

export function assemblesLikeEngine(
  cruiseOptions: OptionFields,
  resolveOptions: OptionFields,
  { environment, plugAndPlay }: Pick<CruiserParts, 'environment' | 'plugAndPlay'>,
): boolean {
  return (
    !plugAndPlay &&
    environment[ENGINE_SWITCH] !== 'off' &&
    environment['NITPICKER_ENGINE'] !== 'off' &&
    coversCruiseOptions(cruiseOptions) &&
    !resolveOptions['resolveLicenses'] &&
    !resolveOptions['resolveDeprecations']
  );
}

function isDependency(value: unknown): value is Dependency {
  return typeof fieldOf(value, 'module') === 'string';
}

function engineAttempt(request: FileRequest): Attempt {
  try {
    return { found: engineDependencies(request) };
  } catch (error) {
    return { failure: error };
  }
}

function dependenciesOf(fileName: string, walk: Walk): Dependency[] {
  const { cruiseOptions, resolveOptions, transpileOptions, parts, lookups } = walk;

  const attempt = engineAttempt({
    fileName,
    cruiseOptions,
    resolveOptions,
    transpileOptions,
    resolve: parts.resolve,
    lookups,
  });

  if ('found' in attempt && attempt.found !== undefined) {
    return attempt.found;
  }

  const output = {
    write(text: string): void {
      walk.skipped.set(fileName, `${walk.skipped.get(fileName) ?? ''}${text}`);
    },
  };

  const extract = isolatedExtract(parts.getDependencies, output);

  return extract(fileName, cruiseOptions, resolveOptions, transpileOptions).filter(isDependency);
}

function followed(dependency: Dependency): boolean {
  return dependency['followable'] === true && dependency['matchesDoNotFollow'] !== true;
}

function dependenciesByFile(sources: readonly string[], walk: Walk): Map<string, Dependency[]> {
  const found = new Map<string, Dependency[]>();
  const queue = [...new Set(sources)];
  const queued = new Set(queue);
  let extractedUpTo = 0;

  for (const [index, file] of queue.entries()) {
    if (index >= extractedUpTo) {
      walk.engine.extract({
        sources: queue.slice(index),
        options: walk.cruiseOptions,
        transpileOptions: walk.transpileOptions,
      });
      extractedUpTo = queue.length;
    }

    const dependencies = dependenciesOf(file, walk);
    found.set(file, dependencies);
    const targets = dependencies.filter(followed).map(({ resolved }) => String(resolved));

    for (const target of targets.filter((candidate) => !queued.has(candidate))) {
      queued.add(target);
      queue.push(target);
    }
  }

  return found;
}

function walkedModules(sources: readonly string[], walk: Walk): Module[] {
  const found = dependenciesByFile(sources, walk);
  const visited = new Set<string>();
  const modules: Module[] = [];

  function visit(source: string): void {
    visited.add(source);
    const dependencies = listOf(found.get(source)).filter(isDependency);
    modules.push({ source, dependencies });
    const warning = walk.skipped.get(source);

    if (warning !== undefined) {
      STDERR_OUTPUT.write(warning);
    }

    for (const dependency of dependencies) {
      const target = String(dependency['resolved']);

      if (followed(dependency) && !visited.has(target)) {
        visit(target);
      }
    }
  }

  for (const source of sources) {
    if (!visited.has(source)) {
      visit(source);
    }
  }

  return modules;
}

function purged(fileSystem: unknown): void {
  const purge = fieldOf(fileSystem, 'purge');

  if (typeof purge === 'function') {
    Reflect.apply(purge, fileSystem, []);
  }
}

function assembled(inputs: CruiserInputs, parts: CruiserParts, engine: EngineHooks): Module[] {
  const [fileAndDirectoryArray, cruiseOptions, resolveOptions, transpileOptions] = inputs;
  parts.clearCaches();
  forgetEngineExtraction();
  const sources = (
    engine.sources(
      { fileAndDirectoryArray, options: cruiseOptions, extensions: scannableExtensions },
      parts.environment,
    ) ?? parts.gather(fileAndDirectoryArray, cruiseOptions)
  ).map(String);

  const lookups = {
    engine,
    matches: patternTest(),
    manifests: manifestCache(),
    followable: followableExtensions(resolveOptions),
    relative: relativeTo(textOf(cruiseOptions['baseDir'])),
  };

  const walk = {
    cruiseOptions,
    resolveOptions,
    transpileOptions,
    parts,
    lookups,
    skipped: new Map(),
    engine,
  };

  const modules = completed(walkedModules(sources, walk)).map((module) =>
    withoutExcludedDynamic(module, cruiseOptions['exclude']),
  );

  purged(resolveOptions['fileSystem']);
  parts.clearCaches();
  forgetEngineExtraction();

  return modules;
}

export function withEngine(
  extract: CruiserExtract,
  parts: CruiserParts,
  engine: EngineHooks,
): CruiserExtract {
  return (...inputs) => {
    const [, cruiseOptions, resolveOptions] = inputs;

    return assemblesLikeEngine(cruiseOptions, resolveOptions, parts)
      ? assembled(inputs, parts, engine)
      : extract(...inputs);
  };
}

export function withEngineModules(extract: CruiserExtract, parts: CruiserParts): CruiserExtract {
  return withEngine(extract, parts, ENGINE_HOOKS);
}
