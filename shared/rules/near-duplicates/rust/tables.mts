import { compareText } from '../../../near-duplicates/tree/keys.mts';
import { nodesOf } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import type { NearFinding, NearPair } from '../near-types.mts';

const PATH = /\w+(?:::\w+)+(?!\w|\s*\()/gu;
const TABLE = '::table';
const PLACED_TABLE = /!$/u;
const OWN_ITEM = /\.rs::(?:[^!~]+::)?table$/u;
const QUERY_MODULE = /::dsl::/u;
const QUERY_TABLE = /(?<module>(?:^|::)(?<table>\w+)!?)::dsl::\k<table>$/u;

function withoutQueryModule(path: string): string {
  return path.replace(QUERY_TABLE, '$<module>::table').replace(QUERY_MODULE, '::');
}

function pathsOf({ value = '', item = '', literal }: TreeNode): string[] {
  const placed = item.split(' ').filter((word) => !word.startsWith('?'));
  const written = placed.some((word) => OWN_ITEM.test(word)) ? [] : (value.match(PATH) ?? []);
  return literal === undefined ? [...written, ...placed].map(withoutQueryModule) : [];
}

function writtenPaths(root: TreeNode): string[] {
  const nodes = nodesOf(root);
  const called = new Set(
    nodes.flatMap(({ kind, children }) => (kind === 'call' ? children.slice(0, 1) : [])),
  );
  return nodes.filter((node) => !(node.kind === 'name' && called.has(node))).flatMap(pathsOf);
}

function moduleOf(path: string): string {
  return path.slice(0, Math.max(path.lastIndexOf('::'), 0));
}

function tablesOf(tree: TreeNode): string[] {
  return writtenPaths(tree)
    .filter((path) => path.endsWith(TABLE) && !OWN_ITEM.test(path))
    .map(moduleOf);
}

function tableParts(node: TreeNode, tables: ReadonlySet<string>): string {
  const parts = writtenPaths(node).filter((path) => {
    const module = moduleOf(path);
    return PLACED_TABLE.test(module) || tables.has(module);
  });
  return [...new Set(parts)].sort(compareText).join(' ');
}

export function differsInTable({ parameters = [] }: NearFinding, pair: NearPair): boolean {
  const tables = new Set(pair.flatMap(({ tree }) => tablesOf(tree)));
  return parameters.some(({ a, b }) => tableParts(a, tables) !== tableParts(b, tables));
}
