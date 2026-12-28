import path from 'node:path';
import { isInside } from '../../discovery/repository-files.mts';
import { cargoUnit } from './cargo/cargo.mts';
import { javascriptUnit, nxUnit, type WorkspaceUnit } from './javascript.mts';
import { jvmUnit } from './jvm.mts';
import { pythonUnit } from './python.mts';
import { typescriptUnit } from './typescript.mts';
import type { DependencyUnit } from '../../project-types.mts';
import { addToGroup } from '../../../../shared/lists/lists.mts';

export type DependencyGraph = ReadonlyMap<string, ReadonlySet<string>> & {
  readonly directOnly?: ReadonlyMap<string, () => boolean>;
  readonly labels?: ReadonlyMap<string, string>;
};
type Edge = { readonly via: string | undefined; readonly directOnly?: (() => boolean) | undefined };
type Edges = ReadonlyMap<string, Edge>;
type UnitReader = (directory: string) => DependencyUnit | undefined;
type Lookup = {
  readonly byName: ReadonlyMap<string, readonly string[]>;
  readonly projectPaths: readonly string[];
  readonly folderOf: (projectPath: string) => string;
};

const READERS: readonly UnitReader[] = [nxUnit, typescriptUnit, pythonUnit, jvmUnit, cargoUnit];

function unitOf(directory: string): WorkspaceUnit {
  const javascript = javascriptUnit(directory);
  const units = [javascript, ...READERS.map((read) => read(directory))].filter(
    (unit) => unit !== undefined,
  );
  return {
    directOnly: javascript?.directOnly ?? new Map(),
    names: units.flatMap((unit) => unit.names),
    needs: units.flatMap((unit) => unit.needs),
    folders: units.flatMap((unit) => unit.folders),
    labels: new Map(units.flatMap((unit) => [...(unit.labels ?? [])])),
  };
}

function edgeKey(from: string, to: string): string {
  return `${from}\u0000${to}`;
}

export function edgeLabel(graph: DependencyGraph, from: string, to: string): string | undefined {
  return graph.labels?.get(edgeKey(from, to));
}

function depthOf(projectPath: string): number {
  return projectPath === '.' ? 0 : projectPath.length + 1;
}

export function deepestProject(
  projectPaths: readonly string[],
  folder: string,
): string | undefined {
  return projectPaths
    .filter((projectPath) => isInside(folder, projectPath))
    .reduce<string | undefined>(
      (deepest, projectPath) =>
        deepest === undefined || depthOf(projectPath) > depthOf(deepest) ? projectPath : deepest,
      undefined,
    );
}

function edgesOf(
  projectPath: string,
  unit: WorkspaceUnit,
  { byName, projectPaths, folderOf }: Lookup,
): Edges {
  const folders = projectPaths.map(folderOf);
  function label(key: string): string | undefined {
    return unit.labels?.get(key);
  }
  const named = unit.needs.flatMap((need) =>
    (byName.get(need) ?? []).map(
      (other) => [other, { via: label(need), directOnly: unit.directOnly?.get(need) }] as const,
    ),
  );
  const located = unit.folders
    .map((folder) => [path.posix.normalize(path.posix.join(folderOf(projectPath), folder)), folder])
    .filter(([resolved]) => resolved !== undefined && !resolved.startsWith('..'))
    .flatMap(([resolved = '', folder = '']) => {
      const deepest = deepestProject(folders, resolved);
      return projectPaths
        .filter((other) => folderOf(other) === deepest)
        .map((other) => [other, { via: label(folder) }] as const);
    });
  const edges = new Map<string, Edge>();
  for (const [other, edge] of [...named, ...located]) {
    if (other !== projectPath) {
      const previous = edges.get(other);
      edges.set(other, previous === undefined ? edge : { via: previous.via ?? edge.via });
    }
  }
  return edges;
}

export function dependencyGraph(
  root: string,
  projectPaths: readonly string[],
  folders: ReadonlyMap<string, string> = new Map(),
): DependencyGraph {
  function folderOf(projectPath: string): string {
    return folders.get(projectPath) ?? projectPath;
  }
  const units = new Map(
    projectPaths.map((projectPath) => [
      projectPath,
      unitOf(path.join(root, folderOf(projectPath))),
    ]),
  );
  const byName = new Map<string, string[]>();
  for (const [projectPath, unit] of units) {
    for (const name of unit.names) {
      addToGroup(byName, name, projectPath);
    }
  }
  const edges = new Map(
    [...units].map(([projectPath, unit]) => [
      projectPath,
      edgesOf(projectPath, unit, { byName, projectPaths, folderOf }),
    ]),
  );
  const labels = new Map<string, string>();
  const directOnly = new Map<string, () => boolean>();
  for (const [from, targets] of edges) {
    for (const [to, edge] of targets) {
      const key = edgeKey(from, to);
      if (edge.via !== undefined) {
        labels.set(key, edge.via);
      }
      if (edge.directOnly !== undefined) {
        directOnly.set(key, edge.directOnly);
      }
    }
  }
  const graph = new Map([...edges].map(([from, targets]) => [from, new Set(targets.keys())]));
  return Object.assign(graph, { labels, directOnly });
}

function reverseEdges(graph: DependencyGraph): Map<string, string[]> {
  const dependents = new Map<string, string[]>();
  for (const [candidate, dependencies] of graph) {
    for (const dependency of dependencies) {
      addToGroup(dependents, dependency, candidate);
    }
  }
  return dependents;
}

function stopsAtDevelopmentDependency(
  graph: DependencyGraph,
  candidate: string,
  current: string,
): boolean {
  const check = graph.directOnly?.get(edgeKey(candidate, current));
  return check !== undefined && check();
}

export function dependentsOf(
  graph: DependencyGraph,
  seeds: ReadonlySet<string>,
): Map<string, string> {
  const reasons = new Map<string, string>();
  const dependents = reverseEdges(graph);
  const reached = new Set(seeds);
  for (const current of reached) {
    for (const candidate of dependents.get(current) ?? []) {
      if (reached.has(candidate)) {
        continue;
      }
      reasons.set(candidate, current);
      if (!dependents.has(candidate) || !stopsAtDevelopmentDependency(graph, candidate, current)) {
        reached.add(candidate);
      }
    }
  }
  return reasons;
}
