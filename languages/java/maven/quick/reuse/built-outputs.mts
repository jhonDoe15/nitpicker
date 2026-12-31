import { cpSync, existsSync, mkdirSync, rmSync } from 'node:fs';
import path from 'node:path';
import { isStrictlyInside } from '../../../../../shared/filesystem.mts';
import { compiledSet, SETS, type Compiled } from './compile-set.mts';
import { demand, type BuiltRequest, type Module } from './freshness.mts';
import { requireUnchangedSince } from './unchanged.mts';

export type { BuiltRequest } from './freshness.mts';
export type BuiltOutputs = { readonly discard: () => void };

type Plan = Pick<Compiled, 'copies' | 'folders'>;

function outputsOf(module: Module): string[] {
  return SETS.flatMap((set) => [
    module[set.output],
    path.join(module.buildDirectory, set.generated),
  ]);
}

function compiledModule(request: BuiltRequest, module: Module): Compiled {
  demand(module.kotlin === undefined);
  const sets = SETS.map((set) => compiledSet(request, module, set));
  return {
    copies: sets.flatMap((set) => set.copies),
    folders: sets.flatMap((set) => set.folders),
    builtAt: sets.reduce((least, set) => Math.min(least, set.builtAt), Number.POSITIVE_INFINITY),
  };
}

function plan(request: BuiltRequest): Plan {
  const { checkout, reactor } = request;
  for (const output of reactor.flatMap(outputsOf)) {
    demand(isStrictlyInside(checkout, output) && !existsSync(output));
  }
  const modules = reactor
    .filter(({ packaging }) => packaging !== 'pom')
    .map((module) => [module, compiledModule(request, module)] as const);
  requireUnchangedSince(
    request,
    new Map(modules.map(([module, compiled]) => [module, compiled.builtAt])),
  );
  return {
    copies: modules.flatMap(([, compiled]) => compiled.copies),
    folders: modules.flatMap(([, compiled]) => compiled.folders),
  };
}

function removeAll(targets: readonly string[]): void {
  for (const target of targets.filter((output) => existsSync(output))) {
    rmSync(target, { recursive: true, force: true });
  }
}

function place({ copies, folders }: Plan): void {
  for (const folder of folders) {
    mkdirSync(folder, { recursive: true });
  }
  for (const { from, to } of copies) {
    cpSync(from, to, { recursive: true, preserveTimestamps: true });
  }
}

export function placeBuiltOutputs(request: BuiltRequest): BuiltOutputs | undefined {
  const placed: string[] = [];
  function discard(): void {
    removeAll(placed);
  }
  try {
    const planned = plan(request);
    for (const output of request.reactor.flatMap(outputsOf)) {
      placed.push(output);
    }
    place(planned);
  } catch {
    discard();
    return undefined;
  }
  return { discard };
}
