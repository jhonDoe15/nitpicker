import type { TSESTree } from '@typescript-eslint/utils';
import { lastOf } from '../../../../../../../shared/lists/lists.mts';
import { chainOf } from '../../../../../../../shared/traversal.mts';

export function ancestorsOf(node: TSESTree.Node): TSESTree.Node[] {
  return chainOf(node.parent, (current) => current.parent);
}

export function outermostWrapper(
  node: TSESTree.Node,
  wrapperTypes: ReadonlySet<string>,
): TSESTree.Node {
  return lastOf(
    chainOf(node, (current) =>
      current.parent !== undefined && wrapperTypes.has(current.parent.type)
        ? current.parent
        : undefined,
    ),
    node,
  );
}
