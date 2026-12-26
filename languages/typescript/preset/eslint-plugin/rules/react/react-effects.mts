import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nodeChildren, nodesWithoutNested } from '../typed/node-views.mts';

const FUNCTION_TYPES = new Set<string>([
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
]);

export function nodesOutsideNestedFunctions(root: TSESTree.Node): TSESTree.Node[] {
  return nodesWithoutNested(root, FUNCTION_TYPES, nodeChildren);
}
