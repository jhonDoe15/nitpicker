import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../typed/node-views.mts';

export const ELEMENT = Symbol('element');

export type Step = string | typeof ELEMENT;

export function keyOf(node: {
  readonly key: TSESTree.Node;
  readonly computed: boolean;
}): string | undefined {
  if (node.computed) {
    return undefined;
  }
  return node.key.type === AST_NODE_TYPES.Literal ? String(node.key.value) : nameOf(node.key);
}

export function memberStep(node: TSESTree.MemberExpression): Step | undefined {
  if (!node.computed) {
    return nameOf(node.property);
  }
  const { property } = node;
  return property.type === AST_NODE_TYPES.Literal && typeof property.value === 'number'
    ? ELEMENT
    : undefined;
}

export function propertyValue(
  node: TSESTree.Node,
  name: Step | undefined,
): TSESTree.Node | undefined {
  if (node.type !== AST_NODE_TYPES.ObjectExpression) {
    return undefined;
  }
  const plain = node.properties.filter((property) => property.type === AST_NODE_TYPES.Property);
  const [property, ...others] = plain.filter((each) => keyOf(each) === name);
  const isKnown =
    plain.length === node.properties.length &&
    plain.every(({ computed }) => !computed) &&
    others.length === 0;
  return isKnown && property?.kind === 'init' ? property.value : undefined;
}

export function isConstAssertion({
  typeAnnotation,
}: TSESTree.TSAsExpression | TSESTree.TSTypeAssertion): boolean {
  return (
    typeAnnotation.type === AST_NODE_TYPES.TSTypeReference &&
    nameOf(typeAnnotation.typeName) === 'const'
  );
}
