import {
  isExplainedCycle,
  type ExplainedCycle,
} from '../../../../../shared/graph/explained-cycles.mts';
import { stronglyConnected } from '../../../../../shared/graph/strongly-connected.mts';
import { RULE_IDS } from '../../../../../shared/policy.mts';
import { exceptionMatcher } from '../../../../../shared/rules/exceptions.mts';
import { listed as untypedListed } from '../../../../../shared/rules/features/feature-boundaries.mts';
import { fieldOf, listOf, textOf, textsOf } from '../../../../../shared/values/readers.mts';
import type { FindingRow, RustPolicy } from '../../rust-types.mts';

const COUPLING_TOOL = 'coupling';
const RULE = RULE_IDS.packageCycle;
const listed: (names: readonly string[]) => string = untypedListed;

export type FeatureView = {
  readonly explainedCycles: readonly ExplainedCycle[];
  featureOf(file: string | undefined): string | undefined;
};

type ModuleGraph = {
  readonly report: unknown;
  readonly checked: ReadonlySet<string>;
  readonly features: FeatureView;
};

type Placed = { readonly file: string; readonly crate: string; readonly module: readonly string[] };

type Edge = { readonly source: string; readonly target: string; readonly files: string };

type Group = { readonly edges: Edge[]; readonly anchor: Map<string, string> };

type Tree = {
  readonly crateOf: ReadonlyMap<string, string>;
  readonly fileOf: ReadonlyMap<string, string>;
  readonly folders: ReadonlySet<string>;
};

function keyOf(crate: string, module: readonly string[]): string {
  return `${crate}\0${module.join('::')}`;
}

function placedModules({ report, checked }: ModuleGraph): Placed[] {
  return listOf(fieldOf(report, 'modules'))
    .map((row) => ({
      file: textOf(fieldOf(row, 'file')),
      crate: textOf(fieldOf(row, 'crate')),
      module: textsOf(fieldOf(row, 'module')),
    }))
    .filter(({ file }) => checked.has(file));
}

function foldersOf(file: string): string[] {
  const parts = file.split('/').slice(0, -1);
  return parts.map((_, index) => `${parts.slice(0, index + 1).join('/')}/`);
}

function moduleTree(placed: readonly Placed[]): Tree {
  return {
    crateOf: new Map(placed.map(({ file, crate }) => [file, crate])),
    fileOf: new Map(placed.map(({ file, crate, module }) => [keyOf(crate, module), file])),
    folders: new Set(placed.flatMap(({ file }) => foldersOf(file))),
  };
}

function divergence(left: readonly string[], right: readonly string[]): number | undefined {
  const shorter = Math.min(left.length, right.length);
  const depth = left.slice(0, shorter).findIndex((part, index) => part !== right[index]);
  return depth === -1 ? undefined : depth;
}

type Sibling = { readonly name: string; readonly file: string };

function sibling(tree: Tree, crate: string, module: readonly string[]): Sibling | undefined {
  const key = keyOf(crate, module);
  const file = tree.fileOf.get(key);
  if (file === undefined) {
    return undefined;
  }
  const folder = file.endsWith('/mod.rs') || tree.folders.has(`${file.slice(0, -'.rs'.length)}/`);
  return module.length === 1 || folder ? { name: module.join('::'), file } : undefined;
}

function addEdge(groups: Map<string, Group>, tree: Tree, row: unknown): void {
  const [from, to] = [textOf(fieldOf(row, 'from')), textOf(fieldOf(row, 'to'))];
  const crate = tree.crateOf.get(from);
  const own = textsOf(fieldOf(row, 'fromModule'));
  const reached = textsOf(fieldOf(row, 'toModule'));
  const depth = divergence(own, reached);
  if (crate === undefined || !tree.crateOf.has(to) || depth === undefined) {
    return;
  }
  const source = sibling(tree, crate, own.slice(0, depth + 1));
  const target = sibling(tree, crate, reached.slice(0, depth + 1));
  if (source === undefined || target === undefined) {
    return;
  }
  record(groups, keyOf(crate, own.slice(0, depth)), { source, target, files: `${from}\0${to}` });
}

type SiblingEdge = { readonly source: Sibling; readonly target: Sibling; readonly files: string };

function record(
  groups: Map<string, Group>,
  parent: string,
  { source, target, files }: SiblingEdge,
): void {
  const group = groups.get(parent) ?? { edges: [], anchor: new Map<string, string>() };
  group.edges.push({ source: source.name, target: target.name, files });
  group.anchor.set(source.name, source.file).set(target.name, target.file);
  groups.set(parent, group);
}

function cycleFinding(module: string, anchor: string, others: readonly string[]): FindingRow {
  return {
    tool: COUPLING_TOOL,
    rule: RULE,
    path: anchor,
    identity: `cycle:${module}`,
    message:
      `Module ${module} is in a dependency cycle with ${listed(others)}. ` +
      'Move what both need down into one of them or into a third module, or invert one dependency behind a trait',
    classification: 'descriptive',
  };
}

function groupFindings({ edges, anchor }: Group, features: FeatureView): FindingRow[] {
  return stronglyConnected([...anchor.keys()], edges)
    .filter((members) => !isExplainedCycle(members, { packaged: edges, anchor, features }))
    .flatMap((members) =>
      members.map((member) =>
        cycleFinding(
          member,
          textOf(anchor.get(member)),
          members.filter((other) => other !== member),
        ),
      ),
    );
}

export function rustCycleFindings(graph: ModuleGraph, policy: RustPolicy): FindingRow[] {
  const tree = moduleTree(placedModules(graph));
  const groups = new Map<string, Group>();
  for (const row of listOf(fieldOf(graph.report, 'imports'))) {
    addEdge(groups, tree, row);
  }
  const isExcepted = exceptionMatcher(policy.exceptions);
  return [...groups.values()]
    .flatMap((group) => groupFindings(group, graph.features))
    .filter((finding) => !isExcepted(RULE, finding.path));
}
