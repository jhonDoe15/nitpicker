import { type Dirent, readFileSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { isStrictlyInside } from '../../../../../shared/filesystem.mts';
import { MAVEN_REPORT_DIRECTORY } from '../../typed/maven-values.mts';
import { demand, liveOf, type BuiltRequest, type Module } from './freshness.mts';

type Times = ReadonlyMap<Module, number>;
type Walk = {
  readonly request: BuiltRequest;
  readonly builtAt: Times;
  readonly oldest: number;
  readonly skipped: ReadonlySet<string>;
};

function requiredBy(
  requires: ReadonlyMap<string, readonly string[]>,
  module: Module,
): ReadonlySet<string> {
  const upstream = new Set(module.requires);
  for (const coordinates of upstream) {
    for (const next of requires.get(coordinates) ?? []) {
      upstream.add(next);
    }
  }
  return upstream;
}

function requireBuiltAfterUpstream(reactor: readonly Module[], builtAt: Times): void {
  const requires = new Map(reactor.map((module) => [module.coordinates, module.requires]));
  const compiled = [...builtAt].filter(([, time]) => Number.isFinite(time));
  for (const [module, own] of builtAt) {
    const upstream = requiredBy(requires, module);
    demand(compiled.every(([other, time]) => !upstream.has(other.coordinates) || own >= time));
  }
}

function contains(basedir: string, file: string): boolean {
  return file === basedir || isStrictlyInside(basedir, file);
}

function limitOf({ request, builtAt, oldest }: Walk, file: string): number {
  const owner = request.reactor
    .filter(({ basedir }) => contains(basedir, file))
    .reduce<Module | undefined>(
      (nearest, module) =>
        nearest === undefined || module.basedir.length > nearest.basedir.length ? module : nearest,
      undefined,
    );
  const own = owner === undefined ? undefined : builtAt.get(owner);
  return own !== undefined && Number.isFinite(own) ? own : oldest;
}

function requireEntry(walk: Walk, file: string, entry: Dirent): void {
  const live = liveOf(walk.request, file);
  const status = statSync(live);
  demand(Math.max(status.mtimeMs, status.ctimeMs) <= limitOf(walk, file));
  demand(entry.isDirectory() || readFileSync(live).equals(readFileSync(file)));
}

function requireFolder(walk: Walk, folder: string): string[] {
  const inner: string[] = [];
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    const file = path.join(folder, entry.name);
    if (walk.skipped.has(file) || entry.name === '.git') {
      continue;
    }
    requireEntry(walk, file, entry);
    if (entry.isDirectory()) {
      inner.push(file);
    }
  }
  return inner;
}

function requireTree(walk: Walk, root: string): void {
  const folders = [root];
  for (const folder of folders) {
    for (const inner of requireFolder(walk, folder)) {
      folders.push(inner);
    }
  }
}

export function requireUnchangedSince(request: BuiltRequest, builtAt: Times): void {
  const times = [...builtAt.values()].filter((time) => Number.isFinite(time));
  demand(times.length > 0);
  requireBuiltAfterUpstream(request.reactor, builtAt);
  const reports = path.dirname(MAVEN_REPORT_DIRECTORY);
  const skipped = new Set(
    request.reactor.flatMap(({ basedir, buildDirectory }) => [
      buildDirectory,
      path.join(basedir, reports),
    ]),
  );
  const oldest = times.reduce((least, time) => Math.min(least, time));
  requireTree({ request, builtAt, oldest, skipped }, request.checkout);
}
