import { compareText } from '../../../near-duplicates/tree/keys.mts';
import { nodesOf } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import type { NearFinding, NearPair } from '../near-types.mts';

const PATH = /\w+(?:::\w+)+(?!\w|\s*\()/gu;
const TABLE = '::table';
const QUERY_MODULE = /::dsl::/u;
const QUERY_TABLE = /(?<module>(?:^|::)(?<table>\w+))::dsl::\k<table>$/u;

function withoutQueryModule(path: string): string {
  return path.replace(QUERY_TABLE, '$<module>::table').replace(QUERY_MODULE, '::');
}

function pathsIn(text: string): string[] {
  return (text.match(PATH) ?? []).map(withoutQueryModule);
}

function writtenPaths(root: TreeNode): string[] {
  const nodes = nodesOf(root);
  const called = new Set(
    nodes.flatMap(({ kind, children }) => (kind === 'call' ? children.slice(0, 1) : [])),
  );
  return nodes
    .filter((node) => !(node.kind === 'name' && called.has(node)))
    .flatMap(({ value = '', item = '', literal }) =>
      literal === undefined ? [value, item].flatMap(pathsIn) : [],
    );
}

function tablesIn(paths: readonly string[]): string[] {
  return paths.filter((path) => path.endsWith(TABLE)).map((path) => path.slice(0, -TABLE.length));
}

export function placedTables(trees: readonly TreeNode[]): ReadonlySet<string> {
  const items = trees.flatMap((tree) => nodesOf(tree).map(({ item = '' }) => item));
  return new Set([...new Set(items)].flatMap((item) => tablesIn(pathsIn(item))));
}

function moduleOf(path: string): string {
  return path.slice(0, path.lastIndexOf('::'));
}

function tableParts(node: TreeNode, tables: ReadonlySet<string>): string {
  const parts = writtenPaths(node).filter((path) => tables.has(moduleOf(path)));
  return [...new Set(parts)].sort(compareText).join(' ');
}

export function differsInTable(
  { parameters = [] }: NearFinding,
  { pair, placed }: { readonly pair: NearPair; readonly placed: ReadonlySet<string> },
): boolean {
  const named = pair.flatMap(({ tree }) => tablesIn(writtenPaths(tree)));
  const tables = new Set([...placed, ...named]);
  return parameters.some(({ a, b }) => tableParts(a, tables) !== tableParts(b, tables));
}
