import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isNode } from '../typed/node-views.mts';
import { TYPE_WRAPPERS, unwrapOf } from '../typed/syntax-views.mts';
type MaybeNode = TSESTree.Node | undefined;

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

export function unwrapped(node: TSESTree.Node): TSESTree.Node;
export function unwrapped(node: MaybeNode): MaybeNode;
export function unwrapped(node: MaybeNode): MaybeNode {
  return unwrapOf(node, TYPE_WRAPPERS);
}

export function staticKey(property: TSESTree.Node): string | undefined {
  if (
    property.type !== AST_NODE_TYPES.Property &&
    property.type !== AST_NODE_TYPES.PropertyDefinition
  ) {
    return undefined;
  }
  if (!property.computed && property.key.type === AST_NODE_TYPES.Identifier) {
    return property.key.name;
  }
  return (
    stringValue(property.key) ??
    (property.key.type === AST_NODE_TYPES.Literal ? String(property.key.value) : undefined)
  );
}

export function memberName(member: TSESTree.MemberExpression): string | undefined {
  if (!member.computed && member.property.type === AST_NODE_TYPES.Identifier) {
    return member.property.name;
  }
  return member.computed ? stringValue(member.property) : undefined;
}
