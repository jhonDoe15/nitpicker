import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';

const BULK_WRITES = new Set(['deleteMany', 'updateMany']);

export function bulkWrite(
  call: TSESTree.CallExpression,
): { method: string; argument: TSESTree.ObjectExpression } | undefined {
  const { callee } = call;
  const [argument] = call.arguments;
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.computed ||
    callee.property.type !== AST_NODE_TYPES.Identifier ||
    !BULK_WRITES.has(callee.property.name) ||
    callee.object.type !== AST_NODE_TYPES.MemberExpression ||
    argument?.type !== AST_NODE_TYPES.ObjectExpression
  ) {
    return undefined;
  }
  return { method: callee.property.name, argument };
}
