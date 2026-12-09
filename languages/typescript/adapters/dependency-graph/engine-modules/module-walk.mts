import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { isolatedExtract } from '../cruiser-hooks/extract-dependencies.mts';
import { ENGINE_SWITCH } from '../engine-extract/engine-dependencies.mts';
import {
  extractWithEngine,
  forgetEngineExtraction,
  readsLikeEngine,
  scannableExtensions,
} from '../engine-extract/engine-hooks.mts';
import { engineSources } from '../engine-sources/gather-sources.mts';
import { STDERR_OUTPUT } from '../shared-graph/cruiser-process.mts';
import { patternTest } from './dependency-types.mts';
import {
  type Dependency,
  type FileRequest,
  type Lookups,
  type OptionFields,
  type ResolveDependency,
  engineDependencies,
  followableExtensions,
} from './file-dependencies.mts';
import { manifestCache } from './manifests.mts';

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

type Module = Readonly<Record<string, unknown>> & {
  readonly source: string;
  readonly dependencies: readonly Dependency[];
};

type Walk = {
  readonly cruiseOptions: OptionFields;
  readonly resolveOptions: OptionFields;
  readonly transpileOptions: unknown;
  readonly parts: CruiserParts;
  readonly lookups: Lookups;
  readonly skipped: Map<string, string>;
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

export function assemblesLikeEngine(
  cruiseOptions: OptionFields,
  resolveOptions: OptionFields,
  { environment, plugAndPlay }: Pick<CruiserParts, 'environment' | 'plugAndPlay'>,
): boolean {
  return (
    !plugAndPlay &&
    environment[ENGINE_SWITCH] !== 'off' &&
    environment['NITPICKER_ENGINE'] !== 'off' &&
    typeof cruiseOptions['baseDir'] === 'string' &&
    walksWholeGraph(cruiseOptions) &&
    !cruiseOptions['experimentalStats'] &&
    cruiseOptions['tsPreCompilationDeps'] === 'specify' &&
    listOf(cruiseOptions['extraExtensionsToScan']).length === 0 &&
    ['exclude', 'includeOnly', 'doNotFollow'].every((name) =>
      isPatternOption(cruiseOptions[name]),
    ) &&
    !resolveOptions['resolveLicenses'] &&
    !resolveOptions['resolveDeprecations'] &&
    readsLikeEngine(cruiseOptions)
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
      extractWithEngine({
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
    const dependencies = found.get(source) ?? [];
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

function asModule(dependency: Dependency): Module {
  return {
    source: String(dependency['resolved']),
    followable: dependency['followable'],
    coreModule: dependency['coreModule'],
    couldNotResolve: dependency['couldNotResolve'],
    matchesDoNotFollow: dependency['matchesDoNotFollow'],
    dependencyTypes: dependency['dependencyTypes'],
    dependencies: [],
  };
}

function completed(modules: readonly Module[]): Module[] {
  const all: Module[] = [];
  const sources = new Set<string>();

  for (const module of modules) {
    const added = module.dependencies
      .filter(
        (dependency) => !(dependency['followable'] || sources.has(String(dependency['resolved']))),
      )
      .map(asModule);

    for (const entry of [module, ...added]) {
      all.push(entry);
      sources.add(entry.source);
    }
  }

  return all;
}

function withoutExcludedDynamic(module: Module, exclude: unknown): Module {
  const dynamic = fieldOf(exclude, 'dynamic');
  const filters = exclude instanceof Object && Object.hasOwn(exclude, 'dynamic');

  const dependencies = module.dependencies.filter(
    (dependency) => !filters || dynamic !== dependency['dynamic'],
  );

  return { ...module, dependencies };
}

function purged(fileSystem: unknown): void {
  const purge = fieldOf(fileSystem, 'purge');

  if (typeof purge === 'function') {
    Reflect.apply(purge, fileSystem, []);
  }
}

function assembled(inputs: CruiserInputs, parts: CruiserParts): Module[] {
  const [fileAndDirectoryArray, cruiseOptions, resolveOptions, transpileOptions] = inputs;
  parts.clearCaches();
  forgetEngineExtraction();
  const sources = (
    engineSources(
      { fileAndDirectoryArray, options: cruiseOptions, extensions: scannableExtensions },
      parts.environment,
    ) ?? parts.gather(fileAndDirectoryArray, cruiseOptions)
  ).map(String);

  const lookups = {
    matches: patternTest(),
    manifests: manifestCache(),
    followable: followableExtensions(resolveOptions),
  };

  const walk = {
    cruiseOptions,
    resolveOptions,
    transpileOptions,
    parts,
    lookups,
    skipped: new Map(),
  };

  const modules = completed(walkedModules(sources, walk)).map((module) =>
    withoutExcludedDynamic(module, cruiseOptions['exclude']),
  );

  purged(resolveOptions['fileSystem']);
  parts.clearCaches();
  forgetEngineExtraction();

  return modules;
}

export function withEngineModules(extract: CruiserExtract, parts: CruiserParts): CruiserExtract {
  return (...inputs) => {
    const [, cruiseOptions, resolveOptions] = inputs;

    return assemblesLikeEngine(cruiseOptions, resolveOptions, parts)
      ? assembled(inputs, parts)
      : extract(...inputs);
  };
}
