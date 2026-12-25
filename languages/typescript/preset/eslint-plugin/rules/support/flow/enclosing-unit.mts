import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { lastOf } from '../../../../../../../shared/lists/lists.mts';

function isFunction(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.FunctionDeclaration ||
    node.type === AST_NODE_TYPES.FunctionExpression ||
    node.type === AST_NODE_TYPES.ArrowFunctionExpression
  );
}

export function enclosingUnit(node: TSESTree.Node): TSESTree.Node {
  const chain = ancestorsOf(node).filter(({ type }) => type !== AST_NODE_TYPES.Program);
  return chain.find(isFunction) ?? lastOf(chain, node);
}
