import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { isNode } from '../typed/node-views.mts';

export function stringValue(node: unknown): string | undefined {
  if (!isNode(node)) {
    return undefined;
  }
  if (node.type === AST_NODE_TYPES.Literal && typeof node.value === 'string') {
    return node.value;
  }
  if (node.type === AST_NODE_TYPES.TemplateLiteral && node.expressions.length === 0) {
    return node.quasis[0]?.value.cooked ?? undefined;
  }
  return undefined;
}
