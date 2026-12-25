import { isLoop, nodesOf } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import type { NearRun } from '../near-types.mts';

export function onlyCombinesFields(
  method: string,
  { tree }: { readonly tree: TreeNode },
  { start, end }: NearRun,
): boolean {
  return (
    method !== 'toString' &&
    !nodesOf(tree).some(
      (node) => isLoop(node) && Number(node.start) <= end && Number(node.end) >= start,
    )
  );
}
