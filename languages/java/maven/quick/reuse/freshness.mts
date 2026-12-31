import { readFileSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { isStrictlyInside } from '../../../../../shared/filesystem.mts';
import type { MavenModule } from '../../typed/maven-values.mts';

export type Module = Pick<
  MavenModule,
  | 'basedir'
  | 'buildDirectory'
  | 'coordinates'
  | 'requires'
  | 'packaging'
  | 'kotlin'
  | 'sourceRoots'
  | 'testSourceRoots'
  | 'resourceRoots'
  | 'outputDirectory'
  | 'testOutputDirectory'
>;
export type BuiltRequest = {
  readonly checkout: string;
  readonly live: string;
  readonly reactor: readonly Module[];
};

export function demand(holds: boolean): asserts holds {
  if (!holds) {
    throw new Error('the last compile does not prove these sources');
  }
}

export function liveOf({ checkout, live }: BuiltRequest, file: string): string {
  demand(file === checkout || isStrictlyInside(checkout, file));
  return path.join(live, path.relative(checkout, file));
}

export function classOf(source: string, roots: readonly string[]): string {
  const root = roots.find((candidate) => isStrictlyInside(candidate, source));
  demand(root !== undefined);
  return `${path.relative(root, source).slice(0, -'.java'.length)}.class`.split(path.sep).join('/');
}

function requiredBy(reactor: readonly Module[], module: Module): Set<string> {
  const requires = new Map(reactor.map((other) => [other.coordinates, other.requires]));
  const upstream = new Set(module.requires);
  for (const coordinates of upstream) {
    requires.get(coordinates)?.forEach((next) => upstream.add(next));
  }
  return upstream;
}

function requireBuiltAfterUpstream(
  reactor: readonly Module[],
  builtAt: ReadonlyMap<Module, number>,
): void {
  for (const [module, own] of builtAt) {
    const upstream = requiredBy(reactor, module);
    for (const [other, time] of builtAt) {
      demand(!upstream.has(other.coordinates) || !Number.isFinite(time) || own >= time);
    }
  }
}

function ownerOf(reactor: readonly Module[], file: string): Module | undefined {
  return reactor
    .filter(({ basedir }) => isStrictlyInside(basedir, file))
    .toSorted((left, right) => right.basedir.length - left.basedir.length)[0];
}

function tracksRemovals({ checkout, reactor }: BuiltRequest, directory: string): boolean {
  const roots = reactor.flatMap((module) => [
    ...module.sourceRoots,
    ...module.testSourceRoots,
    ...module.resourceRoots,
  ]);
  return [...roots, path.join(checkout, '.mvn')].some(
    (root) => directory === root || isStrictlyInside(root, directory),
  );
}

export function requireUnchangedSince(
  request: BuiltRequest,
  builtAt: ReadonlyMap<Module, number>,
): void {
  const { checkout, reactor } = request;
  const times = [...builtAt.values()].filter((time) => Number.isFinite(time));
  demand(times.length > 0);
  requireBuiltAfterUpstream(reactor, builtAt);
  const oldest = Math.min(...times);
  const skipped = reactor.map(({ buildDirectory }) => buildDirectory);
  const pending = [checkout];
  for (let folder = pending.pop(); folder !== undefined; folder = pending.pop()) {
    for (const entry of readdirSync(folder, { withFileTypes: true })) {
      const file = path.join(folder, entry.name);
      if (skipped.includes(file) || entry.name === '.git') {
        continue;
      }
      const owner = ownerOf(reactor, file);
      const own = owner === undefined ? undefined : builtAt.get(owner);
      const limit = own !== undefined && Number.isFinite(own) ? own : oldest;
      const live = liveOf(request, file);
      const status = statSync(live);
      if (entry.isDirectory()) {
        pending.push(file);
        demand(!tracksRemovals(request, file) || status.mtimeMs <= limit);
      } else {
        demand(Math.max(status.mtimeMs, status.ctimeMs) <= limit);
        demand(readFileSync(live).equals(readFileSync(file)));
      }
    }
  }
}
