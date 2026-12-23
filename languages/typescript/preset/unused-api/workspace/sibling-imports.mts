import path from 'node:path';
import type TypeScript from 'typescript';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { importScans } from './import-scans/import-scans.mts';
import type { PackageEntry } from './workspace-types.mts';

type Lookup = (absolute: string) => string | undefined;
type Resolution = {
  readonly owner: Lookup;
  readonly byName: (specifier: string) => string | undefined;
  readonly aliases: readonly (readonly [string, readonly string[]])[];
  readonly baseUrl: string | undefined;
};

export type SiblingRequest = {
  readonly projectRoot: string;
  readonly files: readonly string[];
  readonly packages: readonly PackageEntry[];
  readonly options: TypeScript.CompilerOptions;
  readonly environment?: Environment | undefined;
};

const WILDCARD = '*';

function ownerLookup(directories: readonly string[]): Lookup {
  const longestFirst = [...new Set(directories)]
    .toSorted((left, right) => right.length - left.length)
    .map((directory) => ({ directory, prefix: `${directory}${path.sep}` }));
  const known = new Map<string, string | undefined>();
  return (absolute) => {
    if (!known.has(absolute)) {
      const found = longestFirst.find(
        ({ directory, prefix }) => absolute === directory || absolute.startsWith(prefix),
      );
      known.set(absolute, found?.directory);
    }
    return known.get(absolute);
  };
}

function nameLookup(packages: readonly PackageEntry[]): (specifier: string) => string | undefined {
  const longestFirst = packages.toSorted((left, right) => right.name.length - left.name.length);
  return (specifier) =>
    longestFirst.find(({ name }) => specifier === name || specifier.startsWith(`${name}/`))?.dir;
}

function aliasTargets({ aliases }: Resolution, specifier: string): readonly string[] | undefined {
  for (const [pattern, targets] of aliases) {
    const [prefix = '', suffix = ''] = pattern.split(WILDCARD);
    const wildcard = pattern.includes(WILDCARD);
    const matches = wildcard
      ? specifier.startsWith(prefix) && specifier.endsWith(suffix)
      : specifier === pattern;
    if (matches) {
      const middle = specifier.slice(prefix.length, specifier.length - suffix.length);
      return targets.map((target) => target.replace(WILDCARD, () => middle));
    }
  }
  return undefined;
}

function targetsOf(resolution: Resolution, file: string, specifier: string): readonly string[] {
  const { owner, byName, baseUrl } = resolution;
  if (specifier.startsWith('.')) {
    return [owner(path.resolve(path.dirname(file), specifier))].filter((dir) => dir !== undefined);
  }
  const named = byName(specifier);
  if (named !== undefined) {
    return [named];
  }
  const aliased = aliasTargets(resolution, specifier);
  const candidates = aliased ?? (baseUrl === undefined ? [] : [path.resolve(baseUrl, specifier)]);
  return candidates.map((candidate) => owner(candidate)).filter((dir) => dir !== undefined);
}

function rememberedTargets(
  resolution: Resolution,
): (file: string, specifier: string) => readonly string[] {
  const known = new Map<string, readonly string[]>();
  return (file, specifier) => {
    const key = specifier.startsWith('.') ? `${path.dirname(file)}\0${specifier}` : specifier;
    const found = known.get(key) ?? targetsOf(resolution, file, specifier);
    known.set(key, found);
    return found;
  };
}

function stringOption(options: TypeScript.CompilerOptions, name: string): string | undefined {
  const value: unknown = Reflect.get(options, name);
  return typeof value === 'string' ? value : undefined;
}

/** The `paths` patterns in order, each with its targets made absolute, as the sibling scan matches them. */
export function aliasEntries(
  projectRoot: string,
  options: TypeScript.CompilerOptions,
): [string, string[]][] {
  const base = stringOption(options, 'pathsBasePath') ?? projectRoot;
  return Object.entries(options.paths ?? {}).map(([pattern, targets]) => [
    pattern,
    targets.map((target) => path.resolve(base, target)),
  ]);
}

export function baseUrlOf(options: TypeScript.CompilerOptions): string | undefined {
  return stringOption(options, 'baseUrl');
}

function resolutionOf({ projectRoot, packages, options }: SiblingRequest): Resolution {
  return {
    owner: ownerLookup([projectRoot, ...packages.map(({ dir }) => dir)]),
    byName: nameLookup(packages),
    aliases: aliasEntries(projectRoot, options),
    baseUrl: baseUrlOf(options),
  };
}

function isWithin(directory: string, root: string): boolean {
  return directory === root || directory.startsWith(`${root}${path.sep}`);
}

type Reach = {
  readonly reexporting: readonly string[];
  readonly owner: (file: string) => string | undefined;
  readonly reaches: (file: string) => boolean;
  readonly reached: Set<string>;
};

function newlyReached({ reexporting, owner, reaches, reached }: Reach): string[] {
  return reexporting.flatMap((file) => {
    const found = owner(file);
    return found !== undefined && !reached.has(found) && reaches(file) ? [found] : [];
  });
}

function growReach(reach: Reach): void {
  const pending = newlyReached(reach);
  for (const dir of pending) {
    reach.reached.add(dir);
    for (const found of newlyReached(reach).filter((owner) => !pending.includes(owner))) {
      pending.push(found);
    }
  }
}

export function relevantSiblingFiles(request: SiblingRequest): string[] {
  const { projectRoot, files, packages, environment } = request;
  const resolution = resolutionOf(request);
  const targets = rememberedTargets(resolution);
  const scans = importScans(files, environment);
  const imported = new Map(
    files.map((file) => [
      file,
      new Set((scans.get(file)?.imports ?? []).flatMap((specifier) => targets(file, specifier))),
    ]),
  );
  const reached = new Set(
    [projectRoot, ...packages.map(({ dir }) => dir)].filter((dir) => isWithin(dir, projectRoot)),
  );
  function reaches(file: string): boolean {
    return [...(imported.get(file) ?? [])].some((dir) => reached.has(dir));
  }
  growReach({
    reexporting: files.filter((candidate) => scans.get(candidate)?.reexports === true),
    owner: resolution.owner,
    reaches,
    reached,
  });
  return files.filter((file) => reaches(file));
}
