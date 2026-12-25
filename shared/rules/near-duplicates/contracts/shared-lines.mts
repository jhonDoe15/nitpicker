import { isLoop, nodesOf } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import type { NearRun } from '../near-types.mts';

export function onlyCombinesFields(
  method: string,
  { tree }: { readonly tree: TreeNode },
  { start, end }: NearRun,
): boolean {
  return !nodesOf(tree).some(
    (node) =>
      (isLoop(node) || (method === 'toString' && node.kind === 'if')) &&
      Number(node.start) >= start &&
      Number(node.end) <= end,
  );
}
