import type { TSESTree } from '@typescript-eslint/utils';
import { chainOf } from '../../../../../../../shared/traversal.mts';

export function ancestorsOf(node: TSESTree.Node): TSESTree.Node[] {
  return chainOf(node.parent, (current) => current.parent);
}
