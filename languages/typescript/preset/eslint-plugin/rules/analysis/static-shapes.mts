import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, resolveConstant, type SourceContext } from './constant-resolution.mts';
type KeyOwner = { readonly computed: boolean } & (
  { readonly key: TSESTree.Node } | { readonly property: TSESTree.Node }
);

export function staticKeyName(owner: KeyOwner): string | undefined {
  if (owner.computed) {
    return undefined;
  }
  const key = 'key' in owner ? owner.key : owner.property;
  if (key.type === AST_NODE_TYPES.Identifier) {
    return key.name;
  }
  return key.type === AST_NODE_TYPES.Literal && typeof key.value === 'string'
    ? key.value
    : undefined;
}

export function logicalOperands(
  test: TSESTree.Expression,
  operator: string,
): TSESTree.Expression[] {
  const operands: TSESTree.Expression[] = [];
  const pending = [test];
  for (const node of pending) {
    if (node.type === AST_NODE_TYPES.LogicalExpression && node.operator === operator) {
      pending.push(node.left, node.right);
    } else {
      operands.push(node);
    }
  }
  return operands.sort((first, second) => first.range[0] - second.range[0]);
}

export function containedValues(node: TSESTree.Node): TSESTree.Node[] {
  if (node.type === AST_NODE_TYPES.ObjectExpression) {
    return node.properties.map((property) =>
      property.type === AST_NODE_TYPES.Property ? property.value : property,
    );
  }
  return node.type === AST_NODE_TYPES.ArrayExpression
    ? node.elements.filter((element) => element !== null)
    : [];
}

const ARRAY_METHODS = new Set([
  'map',
  'filter',
  'flatMap',
  'sort',
  'reverse',
  'toSorted',
  'toReversed',
]);
const ARRAY_FACTORIES: Readonly<Record<string, ReadonlySet<string>>> = {
  Array: new Set(['from', 'of']),
  Object: new Set(['keys', 'values', 'entries']),
};
const ARRAY_TYPE_NAMES = new Set(['Array', 'ReadonlyArray']);

function isArrayType(type: TSESTree.TypeNode): boolean {
  if (type.type === AST_NODE_TYPES.TSTypeOperator) {
    return type.typeAnnotation !== undefined && isArrayType(type.typeAnnotation);
  }
  if (type.type === AST_NODE_TYPES.TSTypeReference) {
    return (
      type.typeName.type === AST_NODE_TYPES.Identifier && ARRAY_TYPE_NAMES.has(type.typeName.name)
    );
  }
  return type.type === AST_NODE_TYPES.TSArrayType || type.type === AST_NODE_TYPES.TSTupleType;
}

function declaredAsArray(context: SourceContext, node: TSESTree.Identifier): boolean {
  const definitions = findVariable(context, node, node.name)?.defs;
  const name = definitions?.length === 1 ? definitions[0]?.name : undefined;
  const type =
    name?.type === AST_NODE_TYPES.Identifier ? name.typeAnnotation?.typeAnnotation : undefined;
  return type !== undefined && isArrayType(type);
}

function buildsArray({ callee }: TSESTree.CallExpression): boolean {
  if (callee.type !== AST_NODE_TYPES.MemberExpression || callee.computed) {
    return false;
  }
  const { object, property } = callee;
  if (property.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const factories =
    object.type === AST_NODE_TYPES.Identifier ? ARRAY_FACTORIES[object.name] : undefined;
  return factories?.has(property.name) ?? ARRAY_METHODS.has(property.name);
}

export function isKnownArray(context: SourceContext, node: TSESTree.Node | undefined): boolean {
  if (node === undefined) {
    return false;
  }
  if (node.type === AST_NODE_TYPES.Identifier && declaredAsArray(context, node)) {
    return true;
  }
  const value = resolveConstant(context, node);
  return (
    value.type === AST_NODE_TYPES.ArrayExpression ||
    (value.type === AST_NODE_TYPES.CallExpression && buildsArray(value))
  );
}
