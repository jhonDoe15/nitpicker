import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainEnd } from '../../../lifecycles/scope/close-scopes.mts';
import { unwrap } from './names.mts';

function awaitedArgument(node: TSESTree.Node): TSESTree.Node | undefined {
  const waits =
    node.type === AST_NODE_TYPES.AwaitExpression ||
    (node.type === AST_NODE_TYPES.UnaryExpression && node.operator === 'void');
  return waits ? unwrap(node.argument) : undefined;
}

export function awaited(value: TSESTree.Node): TSESTree.Node {
  return chainEnd(unwrap(value), awaitedArgument);
}
