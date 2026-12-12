import { fieldOf } from '../../../../../../shared/values/readers.mts';
import type { Dependency } from '../file-dependencies.mts';

export type Module = Readonly<Record<string, unknown>> & {
  readonly source: string;
  readonly dependencies: readonly Dependency[];
};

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

export function completed(modules: readonly Module[]): Module[] {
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

export function withoutExcludedDynamic(module: Module, exclude: unknown): Module {
  const dynamic = fieldOf(exclude, 'dynamic');
  const filters = exclude instanceof Object && Object.hasOwn(exclude, 'dynamic');

  const dependencies = module.dependencies.filter(
    (dependency) => !filters || dynamic !== dependency['dynamic'],
  );

  return { ...module, dependencies };
}
