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

function writtenPaths(root: TreeNode): string[] {
  const nodes = nodesOf(root);
  const called = new Set(
    nodes.flatMap(({ kind, children }) => (kind === 'call' ? children.slice(0, 1) : [])),
  );
  return nodes
    .filter((node) => !(node.kind === 'name' && called.has(node)))
    .flatMap(({ value = '', item = '', literal }) =>
      literal === undefined
        ? [value, item].flatMap((text) => (text.match(PATH) ?? []).map(withoutQueryModule))
        : [],
    );
}

function tablesOf(tree: TreeNode): string[] {
  return writtenPaths(tree)
    .filter((path) => path.endsWith(TABLE))
    .map((path) => path.slice(0, -TABLE.length));
}

function moduleOf(path: string): string {
  return path.slice(0, path.lastIndexOf('::'));
}

function tableParts(node: TreeNode, tables: ReadonlySet<string>): string {
  const parts = writtenPaths(node).filter((path) => tables.has(moduleOf(path)));
  return [...new Set(parts)].sort(compareText).join(' ');
}

export function differsInTable({ parameters = [] }: NearFinding, pair: NearPair): boolean {
  const tables = new Set(pair.flatMap(({ tree }) => tablesOf(tree)));
  return (
    tables.size > 0 &&
    parameters.some(({ a, b }) => tableParts(a, tables) !== tableParts(b, tables))
  );
}
