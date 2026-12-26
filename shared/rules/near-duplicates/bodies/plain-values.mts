import { nodesOf } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';

const PLAIN_KINDS = new Set(['name', 'literal', 'this', 'member', 'type', 'call', 'new', 'none']);
const PASSED_THROUGH = new Set<string | undefined>(['?', 'await', '&', '&mut', '*', '-', '...']);
const PLAIN_EXPRESSION =
  /^(?:cast|class|array|new-array|await|!!|dimensions:.*|argument:.*|method_reference:.*)$/u;

function isPlainNode({ kind, value = '' }: TreeNode): boolean {
  return (
    PLAIN_KINDS.has(kind) ||
    (kind === 'unary' && PASSED_THROUGH.has(value)) ||
    (kind === 'expression' && PLAIN_EXPRESSION.test(value))
  );
}

export function isPlainValue(node: TreeNode): boolean {
  return nodesOf(node).every(isPlainNode);
}
