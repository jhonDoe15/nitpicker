import {
  appendAll,
  isBound,
  nodesOf,
  onlyStatement,
} from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import type { NearPair } from '../near-types.mts';

type Allowed = 'reads' | 'reads-and-structs';

const EMPTY: TreeNode = { kind: 'none', children: [] };
const PASSED_THROUGH = new Set<string | undefined>(['?', 'await', '&', '&mut', '*']);
const CONVERTERS = /^(?:Ok|Some|(?:\w+::)*\w+::(?:from|new|try_from))$/u;
const RESULT_WRAPPERS = new Set<string | undefined>(['Ok', 'Some']);

function isFreeName(node: TreeNode): boolean {
  return node.kind === 'name' && !isBound(node);
}

function isStruct({ kind, value }: TreeNode): boolean {
  return kind === 'expression' && value === 'struct_expression';
}

function fieldValues({ children }: TreeNode): TreeNode[] {
  return children
    .slice(1)
    .flatMap((list) => list.children)
    .flatMap((field) => field.children.slice(-1));
}

function convertedParts({
  children: [callee = EMPTY, ...given],
}: TreeNode): readonly TreeNode[] | undefined {
  if (callee.kind === 'member') {
    return given.every(isFreeName) ? callee.children : undefined;
  }
  const converts = given.length === 0 || CONVERTERS.test(String(callee.value));
  return callee.kind === 'name' && converts ? given : undefined;
}

const PARTS: Readonly<Record<string, (node: TreeNode) => readonly TreeNode[] | undefined>> = {
  name: () => [],
  literal: () => [],
  this: () => [],
  member: ({ children }) => children,
  unary: ({ value, children }) => (PASSED_THROUGH.has(value) ? children : undefined),
  call: convertedParts,
};

function partsOf(node: TreeNode, allowed: Allowed): readonly TreeNode[] | undefined {
  return allowed === 'reads-and-structs' && isStruct(node)
    ? fieldValues(node)
    : PARTS[node.kind]?.(node);
}

function onlyReads(nodes: readonly TreeNode[], allowed: Allowed = 'reads'): boolean {
  const pending = [...nodes];
  for (const node of pending) {
    const parts = partsOf(node, allowed);
    if (parts === undefined) {
      return false;
    }
    appendAll(pending, parts);
  }
  return true;
}

function valueInside({ kind, value, children: [first, second] }: TreeNode): TreeNode | undefined {
  if (kind === 'unary' && PASSED_THROUGH.has(value)) {
    return first;
  }
  const wraps = kind === 'call' && first?.kind === 'name' && RESULT_WRAPPERS.has(first.value);
  return wraps ? second : undefined;
}

function unwrapped(node: TreeNode): TreeNode {
  const layers = [node];
  let innermost = node;
  for (const layer of layers) {
    innermost = layer;
    const inside = valueInside(layer);
    appendAll(layers, inside === undefined ? [] : [inside]);
  }
  return innermost;
}

function resultOf({ children }: TreeNode): TreeNode {
  const statement = onlyStatement(children[2]);
  const returns = statement?.kind === 'return' || statement?.kind === 'evaluate';
  return unwrapped((returns ? statement.children[0] : undefined) ?? EMPTY);
}

function isForwarding({ kind, children: [callee = EMPTY, ...given] }: TreeNode): boolean {
  return kind === 'call' && onlyReads(callee.kind === 'member' ? [callee, ...given] : given);
}

function readsOneValue(node: TreeNode): boolean {
  const read = nodesOf(node).filter((inner) => isBound(inner) || inner.kind === 'this');
  return new Set(read.map(({ value }) => value)).size === 1;
}

function isPlain(tree: TreeNode): boolean {
  const result = resultOf(tree);
  return (
    isForwarding(result) ||
    (isStruct(result) && onlyReads([result], 'reads-and-structs') && readsOneValue(result))
  );
}

export function onlyHandOn(pair: NearPair): boolean {
  return pair.every(({ tree }) => isPlain(tree));
}
