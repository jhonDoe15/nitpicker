import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, resolveConstant, type SourceContext } from './constant-resolution.mts';
import { chainOf } from '../typed/node-views.mts';
import { appendAll } from '../../../../../../shared/lists/lists.mts';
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
const ARRAY_FACTORIES = new Map([
  ['Array', new Set(['from', 'of'])],
  ['Object', new Set(['keys', 'values', 'entries'])],
]);
const ARRAY_TYPE_NAMES = new Set(['Array', 'ReadonlyArray']);
const EMPTY_TYPES = new Set<string>(['TSUndefinedKeyword', 'TSNullKeyword']);

const OTHER = 'other';
const ARRAY = 'array';
type ArrayShape = typeof ARRAY | typeof OTHER | readonly TSESTree.TypeNode[];

function referenceShape({ typeName, typeArguments }: TSESTree.TSTypeReference): ArrayShape {
  const name = typeName.type === AST_NODE_TYPES.Identifier ? typeName.name : '';
  const [argument] = typeArguments?.params ?? [];
  if (name === 'Readonly' && argument !== undefined) {
    return [argument];
  }
  return ARRAY_TYPE_NAMES.has(name) ? ARRAY : OTHER;
}

function arrayShape(type: TSESTree.TypeNode): ArrayShape {
  if (type.type === AST_NODE_TYPES.TSTypeOperator) {
    return [type.typeAnnotation].filter((inner) => inner !== undefined);
  }
  if (type.type === AST_NODE_TYPES.TSUnionType) {
    return type.types.filter((member) => !EMPTY_TYPES.has(member.type));
  }
  if (type.type === AST_NODE_TYPES.TSTypeReference) {
    return referenceShape(type);
  }
  const written =
    type.type === AST_NODE_TYPES.TSArrayType || type.type === AST_NODE_TYPES.TSTupleType;
  return written ? ARRAY : OTHER;
}

function isArrayType(type: TSESTree.TypeNode): boolean {
  const pending = [type];
  let found = false;
  for (const current of pending) {
    const shape = arrayShape(current);
    if (shape === OTHER) {
      return false;
    }
    if (shape === ARRAY) {
      found = true;
    } else {
      appendAll(pending, shape);
    }
  }
  return found;
}

function declaredAsArray(context: SourceContext, node: TSESTree.Identifier): boolean {
  const definitions = findVariable(context, node, node.name)?.defs;
  const name = definitions?.length === 1 ? definitions[0]?.name : undefined;
  if (name?.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const type = name.typeAnnotation?.typeAnnotation;
  return (
    name.parent.type === AST_NODE_TYPES.RestElement || (type !== undefined && isArrayType(type))
  );
}

type MethodCall = { readonly object: TSESTree.Node; readonly method: string };

function methodCall(node: TSESTree.Node): MethodCall | undefined {
  const call = node.type === AST_NODE_TYPES.ChainExpression ? node.expression : node;
  if (call.type !== AST_NODE_TYPES.CallExpression) {
    return undefined;
  }
  const { callee } = call;
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.property.type === AST_NODE_TYPES.Identifier
    ? { object: callee.object, method: callee.property.name }
    : undefined;
}

function splitsText(context: SourceContext, receiver: TSESTree.Node): boolean {
  const links = chainOf<TSESTree.Node>(receiver, (link) => {
    const call = methodCall(resolveConstant(context, link));
    return call?.object;
  });
  return links.some((link) => methodCall(resolveConstant(context, link))?.method === 'split');
}

export function buildsArray(context: SourceContext, node: TSESTree.Node): boolean {
  const call = methodCall(node);
  if (call === undefined) {
    return false;
  }
  const { object, method } = call;
  const factories =
    object.type === AST_NODE_TYPES.Identifier ? ARRAY_FACTORIES.get(object.name) : undefined;
  return factories?.has(method) ?? (ARRAY_METHODS.has(method) && !splitsText(context, object));
}

export function isKnownArray(context: SourceContext, node: TSESTree.Node | undefined): boolean {
  if (node === undefined) {
    return false;
  }
  if (node.type === AST_NODE_TYPES.Identifier && declaredAsArray(context, node)) {
    return true;
  }
  const value = resolveConstant(context, node);
  return value.type === AST_NODE_TYPES.ArrayExpression || buildsArray(context, value);
}
