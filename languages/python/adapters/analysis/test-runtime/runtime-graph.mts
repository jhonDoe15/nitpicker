import path from 'node:path';
import { importEdges } from '../python-coupling.mts';
import { EDGE_KINDS } from '../../../../../shared/rules/test-runtime/classify.mts';
import { keptName } from '../../../libraries/import-names.mts';
import { importsSeenByTests, namedEdges } from './roots/import-roots.mts';
import { INIT } from './pytest/constants.mts';
import { createFixtureScope } from './pytest/fixture-reach.mts';
import type { ImportsByFile, OtherModule, PythonModule } from '../typed/python-graph-types.mts';
import type {
  FileEdge,
  FixtureReach,
  GraphEdge,
  GraphEntry,
  Literals,
  RuntimeGraph,
} from './typed/runtime-types.mts';

const NO_FIXTURES: FixtureReach = { files: [], unresolved: new Set(), marks: new Set() };

function runtimeTargets(bySource: ReadonlyMap<string, readonly FileEdge[]>): Map<string, string[]> {
  return new Map(
    [...bySource].map(([source, edges]) => [
      source,
      edges.filter(({ kind }) => kind === EDGE_KINDS.RUNTIME).map(({ target }) => target),
    ]),
  );
}

export function buildRuntimeGraph({
  modules,
  others = [],
  imports,
  literals = {},
  fixtureTests = [],
}: {
  modules: readonly PythonModule[];
  others?: readonly OtherModule[];
  imports: ImportsByFile;
  literals?: Literals;
  fixtureTests?: readonly string[];
}): RuntimeGraph {
  const entries = graphEntries(modules, others);
  const fileOf = new Map(
    entries.map(({ module, file }): [string, string] => [module, file]).reverse(),
  );
  const fileEdges = [
    ...importEdges(entries, importsSeenByTests({ entries, imports, literals })),
    ...namedEdges({ entries, others, literals }),
  ].map((edge): FileEdge => ({
    ...edge,
    source: keptName(fileOf.get(edge.source), edge.source),
    target: keptName(fileOf.get(edge.target), edge.target),
  }));
  const bySource = Map.groupBy(fileEdges, ({ source }) => source);
  const importedFiles = runtimeTargets(bySource);
  const helpers = new Set(others.map(({ file }) => file));
  const reach = createFixtureScope({
    files: others.map(({ file }) => file),
    literals,
    fileOfModule: fileOf,
    importedFiles,
    isHelper: (file) => helpers.has(file),
  });
  const fixtures = new Map(fixtureTests.map((test): [string, FixtureReach] => [test, reach(test)]));
  return {
    fixtures: (test) => fixtures.get(test) ?? NO_FIXTURES,
    edges: graphEdges({ entries, bySource, fixtures }),
  };
}

function graphEntries(
  modules: readonly PythonModule[],
  others: readonly OtherModule[],
): GraphEntry[] {
  return [
    ...modules.map((entry) => ({ ...entry, production: true })),
    ...others.map((entry) => ({ ...entry, production: false })),
  ].map((entry) => ({ ...entry, isPackage: path.posix.basename(entry.file) === INIT }));
}

function graphEdges({
  entries,
  bySource,
  fixtures,
}: {
  readonly entries: readonly GraphEntry[];
  readonly bySource: ReadonlyMap<string, readonly FileEdge[]>;
  readonly fixtures: ReadonlyMap<string, FixtureReach>;
}): Map<string, GraphEdge[]> {
  return new Map(
    entries.map(({ file }): [string, GraphEdge[]] => [
      file,
      [
        ...(bySource.get(file) ?? []),
        ...(fixtures.get(file)?.files ?? []).map((target): GraphEdge => ({
          target,
          kind: EDGE_KINDS.RUNTIME,
        })),
      ].map(({ target, kind, dynamic }) => ({ target, kind, dynamic })),
    ]),
  );
}
