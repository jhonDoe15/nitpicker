import { isBuiltin } from 'node:module';
import path from 'node:path';
import { memoized } from '../../../../../shared/values/caching/memoized.mts';
import { fieldOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import type { ExtractedDependency } from '../engine-extract/engine-dependencies.mts';
import type { engineAnswer, engineFile } from '../engine-extract/engine-hooks.mts';
import { type PatternTest, dependencyTypesOf, extensionOf } from './dependency-types.mts';
import { type ManifestCache, manifestFor } from './manifests.mts';

export type OptionFields = Readonly<Record<string, unknown>>;

export type Dependency = Readonly<Record<string, unknown>> & { readonly module: string };

export type ResolveDependency = (
  dependency: Dependency,
  baseDirectory: string,
  fileDirectory: string,
  resolveOptions: OptionFields,
  transpileOptions: unknown,
) => Record<string, unknown>;

export type EngineAccess = {
  readonly file: typeof engineFile;
  readonly answer: typeof engineAnswer;
};

export type Lookups = {
  readonly engine: EngineAccess;
  readonly matches: PatternTest;
  readonly manifests: ManifestCache;
  readonly followable: ReadonlySet<unknown>;
  readonly relative: (file: string) => string;
};

export type FileRequest = {
  readonly fileName: string;
  readonly cruiseOptions: OptionFields;
  readonly resolveOptions: OptionFields;
  readonly transpileOptions: unknown;
  readonly resolve: ResolveDependency;
  readonly lookups: Lookups;
};

type Resolution = {
  readonly resolved: string;
  readonly coreModule: boolean;
  readonly followable: boolean;
  readonly couldNotResolve: boolean;
};

const UNFOLLOWABLE = new Set(['.json', '.node', '.css', '.sass', '.scss', '.stylus', '.less']);

const TS_VARIANT_SOURCES = new Set(['.js', '.jsx', '.mjs', '.cjs']);

const PROTOCOL_ONLY = new Set([
  'node:sea',
  'node:sqlite',
  'node:test',
  'node:test/reporters',
  'bun:ffi',
  'bun:jsc',
  'bun:sqlite',
  'bun:test',
  'bun:wrap',
]);

const MODULE_ATTRIBUTES =
  /^(?<protocol>node:|file:|data:|bun:)(?:(?<mimeType>[^,]+),)?(?<module>.+)$/u;

export function followableExtensions(resolveOptions: OptionFields): ReadonlySet<unknown> {
  return new Set(
    listOf(resolveOptions['extensions']).filter(
      (extension) => typeof extension !== 'string' || !UNFOLLOWABLE.has(extension),
    ),
  );
}

function protocolModule(protocol: string, name: string): string {
  const named = protocol + name;
  const jsProtocol = protocol === 'node:' || protocol === 'bun:';

  return jsProtocol && !PROTOCOL_ONLY.has(named) ? name : named;
}

function moduleAttributes(text: string): Record<string, string> {
  const groups: Record<string, string | undefined> = MODULE_ATTRIBUTES.exec(text)?.groups ?? {};
  const { protocol, mimeType } = groups;
  const name = groups['module'];

  if (protocol === undefined || name === undefined) {
    return { module: text };
  }

  return {
    module: protocolModule(protocol, name),
    protocol,
    ...(mimeType ? { mimeType } : {}),
  };
}

function isCoreModule(name: string, resolveOptions: OptionFields): boolean {
  const builtIns = resolveOptions['builtInModules'];
  const override = fieldOf(builtIns, 'override');

  if (override) {
    return listOf(override).includes(name);
  }

  const added = listOf(fieldOf(builtIns, 'add'));

  return isBuiltin(name) || name.startsWith('bun:') || added.includes(name);
}

function baseDirectoryOf(request: FileRequest): string {
  return textOf(request.cruiseOptions['baseDir']);
}

export function relativeTo(baseDirectory: string): Lookups['relative'] {
  return memoized((file) => path.relative(baseDirectory, file).replaceAll(path.sep, '/'));
}

function engineResolution(name: string, request: FileRequest, fileDirectory: string) {
  const base: Resolution = {
    resolved: name,
    coreModule: false,
    followable: false,
    couldNotResolve: false,
  };

  if (isCoreModule(name, request.resolveOptions)) {
    return { ...base, coreModule: true };
  }

  const { resolveOptions } = request;
  const answer = request.lookups.engine.answer({ moduleName: name, fileDirectory, resolveOptions });

  if (answer === undefined) {
    return undefined;
  }

  if ('missing' in answer) {
    const retried = TS_VARIANT_SOURCES.has(path.extname(name));

    return retried ? undefined : { ...base, couldNotResolve: true };
  }

  const resolved = request.lookups.relative(answer.resolved);

  return {
    ...base,
    resolved,
    followable: request.lookups.followable.has(extensionOf(resolved)),
  };
}

function resolvedDependency(dependency: Dependency, request: FileRequest): Record<string, unknown> {
  const baseDirectory = baseDirectoryOf(request);
  const fileDirectory = path.join(baseDirectory, path.dirname(request.fileName));
  const name = dependency.module.slice(dependency.module.lastIndexOf('!') + 1);
  const found = engineResolution(name, request, fileDirectory);

  if (found === undefined) {
    const { resolveOptions, transpileOptions } = request;

    return request.resolve(
      dependency,
      baseDirectory,
      fileDirectory,
      resolveOptions,
      transpileOptions,
    );
  }

  const { lookups, resolveOptions, transpileOptions } = request;

  const manifest = manifestFor(
    { fileDirectory, baseDirectory },
    resolveOptions['combinedDependencies'],
    lookups.manifests,
  );

  const dependencyTypes = dependencyTypesOf({ ...dependency, ...found }, name, {
    manifest,
    resolveOptions,
    baseDirectory,
    transpileOptions,
    matches: lookups.matches,
  });

  const unchanged = found.coreModule || found.couldNotResolve;
  const resolved = unchanged ? found.resolved : found.resolved.replaceAll('\u0000#', '#');

  return { ...found, resolved, dependencyTypes };
}

function intersects(left: readonly unknown[], right: readonly unknown[]): boolean {
  return left.length > 0 && right.length > 0 && left.some((item) => right.includes(item));
}

function patternMatches(option: unknown, text: unknown, request: FileRequest): boolean {
  const pattern = fieldOf(option, 'path');

  return (
    typeof pattern === 'string' &&
    pattern.length > 0 &&
    request.lookups.matches(pattern, String(text))
  );
}

function matchesDoNotFollow(resolution: Record<string, unknown>, request: FileRequest): boolean {
  const doNotFollow = request.cruiseOptions['doNotFollow'];
  const types = fieldOf(doNotFollow, 'dependencyTypes');
  const byType = types ? intersects(listOf(resolution['dependencyTypes']), listOf(types)) : false;

  return patternMatches(doNotFollow, resolution['resolved'], request) || byType;
}

type NamedImport = { readonly module: string; readonly dynamic: boolean };

function importKey({ module, dynamic }: NamedImport): string {
  return `${String(dynamic)}\0${module}`;
}

function preCompilationMarked(
  dependencies: readonly ExtractedDependency[],
  kept: readonly NamedImport[],
): Dependency[] {
  const keptKeys = new Set(kept.map(importKey));
  return dependencies.map((dependency) =>
    keptKeys.has(importKey(dependency))
      ? { ...dependency, preCompilationOnly: false }
      : {
          ...dependency,
          preCompilationOnly: true,
          dependencyTypes: [...dependency.dependencyTypes, 'pre-compilation-only'],
        },
  );
}

function uniqueKey(dependency: Dependency): string {
  const typeOnly = listOf(dependency['dependencyTypes']).includes('type-only');

  return `${dependency.module} ${String(dependency['moduleSystem'])} ${String(typeOnly)}`;
}

function uniqueByKey(dependencies: readonly Dependency[]): Dependency[] {
  const seen = new Set<string>();

  return dependencies.filter((dependency) => {
    const key = uniqueKey(dependency);
    const fresh = !seen.has(key);
    seen.add(key);

    return fresh;
  });
}

function kept(resolved: unknown, request: FileRequest): boolean {
  const { exclude, includeOnly } = request.cruiseOptions;

  const included = !fieldOf(includeOnly, 'path') || patternMatches(includeOnly, resolved, request);

  return !patternMatches(exclude, resolved, request) && included;
}

export function engineDependencies(request: FileRequest): Dependency[] | undefined {
  const { fileName, cruiseOptions, transpileOptions } = request;
  const found = request.lookups.engine.file(cruiseOptions, fileName, transpileOptions);

  if (found === undefined) {
    return undefined;
  }

  const systems = listOf(cruiseOptions['moduleSystems']);
  const extracted = found.dependencies.filter(({ moduleSystem }) => systems.includes(moduleSystem));

  const named = preCompilationMarked(extracted, found.kept).map((dependency) => ({
    ...dependency,
    ...moduleAttributes(dependency.module),
  }));

  return uniqueByKey(named)
    .map((dependency): Dependency => {
      const resolution = resolvedDependency(dependency, request);
      const skipped = matchesDoNotFollow(resolution, request);

      return {
        ...dependency,
        ...resolution,
        followable: resolution['followable'] === true && !skipped,
        matchesDoNotFollow: skipped,
      };
    })
    .filter((dependency) => kept(dependency['resolved'], request))
    .map((dependency) => ({ dependency, key: uniqueKey(dependency) }))
    .sort((left, right) => left.key.localeCompare(right.key))
    .map(({ dependency }) => dependency);
}
