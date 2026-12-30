import { listOf } from '../../../../../shared/values/readers.mts';
import { type Options, fields, present, property } from './cli-steps.mts';
import { type Cruiser, call } from './cruiser-source.mts';

type Keeps = (target: unknown) => boolean;

type Tests = { readonly module: Keeps; readonly dependency: Keeps };

const RESHAPING_FILTERS = ['focus', 'reaches', 'highlight'];

function kept(modules: unknown, tests: Tests): Options[] {
  return listOf(modules)
    .filter(tests.module)
    .map((module) => ({
      ...fields(module),
      dependencies: listOf(property(module, 'dependencies')).filter(tests.dependency),
    }));
}

function testsOf(matches: Tests, wanted: boolean): Tests {
  return {
    module: (target) => matches.module(target) === wanted,
    dependency: (target) => matches.dependency(target) === wanted,
  };
}

/**
 * The modules the `exclude` and `includeOnly` options leave, as dependency-cruiser's own filters give them, which
 * copy the whole graph first. A graph with any other filter goes to those filters.
 */
export async function filteredModules(
  modules: unknown,
  options: Options,
  cruiser: Cruiser,
): Promise<unknown> {
  const source = 'graph-utl/match-facade.mjs';
  if (RESHAPING_FILTERS.some((name) => present(options[name]))) {
    return call(await cruiser.exported('graph-utl/filter-bank.mjs', 'applyFilters'), [
      modules,
      options,
    ]);
  }
  const moduleMatches = await cruiser.exported(source, 'moduleMatchesFilter');
  const dependencyMatches = await cruiser.exported(source, 'dependencyMatchesFilter');
  function filtered(current: unknown, name: string, wanted: boolean): unknown {
    const filter = options[name];
    if (!present(property(filter, 'path'))) {
      return current;
    }
    const matches: Tests = {
      module: (target) => call(moduleMatches, [target, filter]) === true,
      dependency: (target) => call(dependencyMatches, [target, filter]) === true,
    };
    return kept(current, testsOf(matches, wanted));
  }
  return filtered(filtered(modules, 'exclude', false), 'includeOnly', true);
}
