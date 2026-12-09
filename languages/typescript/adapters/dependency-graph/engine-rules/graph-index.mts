import { addToGroup, appendAll, reachableFrom } from '../../../../../shared/lists/lists.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { components } from './components.mts';

export type Step = { readonly name: unknown; readonly dependencyTypes: unknown };

type Edge = {
  readonly name: unknown;
  readonly dependency: unknown;
  readonly onward: readonly Edge[];
};

type Vertices = ReadonlyMap<unknown, readonly Edge[]>;

export type GraphIndex = {
  readonly hasEveryTarget: () => boolean;
  readonly getCycle: (initialSource: unknown, currentSource: unknown) => Step[];
  readonly getPath: (from: unknown, to: unknown) => Step[];
};

type CycleSearch = {
  readonly vertices: Vertices;
  readonly initial: unknown;
  readonly inCycle: (name: unknown) => boolean;
  readonly visited: Set<unknown>;
};

type PathSearch = {
  readonly vertices: Vertices;
  readonly to: unknown;
  readonly canReach: (name: unknown) => boolean;
  readonly visited: Set<unknown>;
};

function edgeName(dependency: unknown): unknown {
  const name = fieldOf(dependency, 'name');

  return name ? name : fieldOf(dependency, 'resolved');
}

function stepOf({ name, dependency }: Edge): Step {
  return { name, dependencyTypes: fieldOf(dependency, 'dependencyTypes') ?? [] };
}

function vertexMap(modules: readonly unknown[], indexAttribute: string): Vertices {
  const last = new Map(modules.map((module) => [fieldOf(module, indexAttribute), module]));
  const sources = Array.from(last, ([source, module]) => {
    const edges: Edge[] = [];

    return { source, module, edges };
  });
  const vertices = new Map(sources.map(({ source, edges }) => [source, edges]));

  for (const { module, edges } of sources) {
    appendAll(
      edges,
      listOf(fieldOf(module, 'dependencies')).map((dependency) => {
        const name = edgeName(dependency);

        return { name, dependency, onward: vertices.get(name) ?? [] };
      }),
    );
  }

  return vertices;
}

function reverseMap(vertices: Vertices): ReadonlyMap<unknown, unknown[]> {
  const reverse = new Map<unknown, unknown[]>();

  const pairs = [...vertices].flatMap(([source, edges]) =>
    edges.map(({ name }) => [name, source] as const),
  );

  for (const [name, source] of pairs) {
    addToGroup(reverse, name, source);
  }

  return reverse;
}

function cycleFrom(search: CycleSearch, current: Edge): Step[] {
  const edges = current.onward.filter(({ name }) => !search.visited.has(name));
  const back = edges.find(({ name }) => name === search.initial);

  if (back !== undefined) {
    return search.initial === current.name ? [stepOf(back)] : [stepOf(current), stepOf(back)];
  }

  for (const edge of edges) {
    search.visited.add(edge.name);
    const cycle = search.inCycle(edge.name) ? cycleFrom(search, edge) : [];

    if (cycle.length > 0 && !cycle.some(({ name }) => name === current.name)) {
      return [stepOf(current), ...cycle];
    }
  }

  return [];
}

function pathFrom(search: PathSearch, from: unknown): Step[] {
  search.visited.add(from);

  for (const edge of search.vertices.get(from) ?? []) {
    if (search.visited.has(edge.name)) {
      continue;
    }
    if (edge.name === search.to) {
      return [stepOf(edge)];
    }
    const path = search.canReach(edge.name) ? pathFrom(search, edge.name) : [];

    if (path.length > 0) {
      return [stepOf(edge), ...path];
    }
  }

  return [];
}

function ancestorCache(vertices: Vertices): (to: unknown) => ReadonlySet<unknown> {
  let reverse: ReadonlyMap<unknown, unknown[]> | undefined;
  const cache = new Map<unknown, ReadonlySet<unknown>>();

  return (to) => {
    const known = cache.get(to);

    if (known !== undefined) {
      return known;
    }
    reverse ??= reverseMap(vertices);
    const lookup = reverse;
    const found = reachableFrom([to], (name) => lookup.get(name) ?? []);

    cache.set(to, found);

    return found;
  };
}

function cycleSearch(vertices: Vertices): GraphIndex['getCycle'] {
  let component: ReadonlyMap<unknown, number> | undefined;

  return (initial, currentSource) => {
    component ??= components(vertices);
    const known = component;
    const current = vertices.get(initial)?.find(({ name }) => name === currentSource);

    return current === undefined || known.get(currentSource) !== known.get(initial)
      ? []
      : cycleFrom(
          {
            vertices,
            initial,
            inCycle: (name) => known.get(name) === known.get(initial),
            visited: new Set(),
          },
          current,
        );
  };
}

export function graphIndex(modules: readonly unknown[], indexAttribute = 'source'): GraphIndex {
  const vertices = vertexMap(modules, indexAttribute);
  const ancestors = ancestorCache(vertices);

  return {
    hasEveryTarget: () =>
      [...vertices.values()].every((edges) => edges.every(({ name }) => vertices.has(name))),
    getCycle: cycleSearch(vertices),
    getPath(from, to) {
      const reaching = ancestors(to);

      return reaching.has(from)
        ? pathFrom(
            { vertices, to, canReach: (name) => reaching.has(name), visited: new Set() },
            from,
          )
        : [];
    },
  };
}
