import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberName, unwrapped } from './security-values.mts';

export function lastName(node: TSESTree.Node): string | undefined {
  const named = unwrapped(node);
  if (named.type === AST_NODE_TYPES.MemberExpression) {
    return memberName(named);
  }
  return named.type === AST_NODE_TYPES.Identifier ? named.name : undefined;
}
