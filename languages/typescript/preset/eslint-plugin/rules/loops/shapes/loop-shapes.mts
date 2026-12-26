import { type TSESTree } from '@typescript-eslint/utils';
import { isNode, type VisitorKeys } from '../../typed/node-views.mts';
export type { VisitorKeys };

export function childrenOf(node: TSESTree.Node, visitorKeys: VisitorKeys): TSESTree.Node[] {
  const keys = [visitorKeys[node.type]].flat().filter((key) => key !== undefined);
  return keys.flatMap((key) => {
    const value: unknown = Reflect.get(node, key);
    const items: readonly unknown[] = Array.isArray(value) ? value : [value];
    return items.filter(isNode);
  });
}
