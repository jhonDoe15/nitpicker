import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';

export function waysOf(node: TSESTree.Node): readonly TSESTree.Node[] {
  if (node.type === AST_NODE_TYPES.ConditionalExpression) {
    return [node.consequent, node.alternate];
  }
  return node.type === AST_NODE_TYPES.LogicalExpression ? [node.left, node.right] : [];
}
