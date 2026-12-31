import { lazily, projectModules } from '../project-modules.mts';
import { EVERYTHING, NAMED_EXPORTS, isCovered, reexportGraph } from '../reexport-graph.mts';
import type { GraphNode, Reference, ResolvedModule } from '../typed/graph-types.mts';
import { projectFiles } from './project-files.mts';
import type { ScanAsked, ScanUses } from './scan-types.mts';

function usesOf(module: ResolvedModule): Reference[] {
  return [
    ...module.references,
    ...module.edges.map((edge) => ({
      source: edge.source,
      imported: edge.star ? NAMED_EXPORTS : edge.imported,
    })),
  ];
}

function isTested(used: ReadonlySet<string>, node: GraphNode): boolean {
  return node.name === EVERYTHING || node.name === NAMED_EXPORTS
    ? [...used].some((key) => key.startsWith(`${node.file}\0`))
    : isCovered(used, node);
}

export function nodeUses(asked: ScanAsked): ScanUses | undefined {
  const moduleOf = projectModules(asked);
  const graph = reexportGraph(moduleOf);
  const reexports = asked.entryFiles.flatMap((file) => graph.chainsOf(file));
  if (reexports.length === 0) {
    return undefined;
  }
  const { files, productionFiles, supportFiles } = projectFiles(asked);
  const testUsed = graph.usedBy(supportFiles.map(moduleOf).flatMap(usesOf));
  const chains = reexports.filter(({ node }) => isTested(testUsed, node));
  if (chains.length === 0) {
    return undefined;
  }
  return {
    chains,
    testUsed,
    surface: () => graph.surfaceOf(asked.publicFiles(files)),
    productionUsed: lazily(() =>
      graph.usedBy(productionFiles.map(moduleOf).flatMap(({ references }) => references)),
    ),
  };
}
