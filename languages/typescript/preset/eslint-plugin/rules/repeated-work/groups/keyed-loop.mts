import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, type SourceContext } from '../../analysis/constant-resolution.mts';
import { contains } from '../../typed/node-views.mts';
import { openRepeat, type Repeat } from '../support/loop-invariance.mts';

type Node = TSESTree.Node;

const MAP_TYPES = new Set(['Map', 'ReadonlyMap']);
const MAX_DEPTH = 4;

function aliasedType(context: SourceContext, name: string, from: Node): Node | undefined {
  const definition = findVariable(context, from, name)?.defs[0]?.node as Node | undefined;
  return definition?.type === AST_NODE_TYPES.TSTypeAliasDeclaration
    ? definition.typeAnnotation
    : undefined;
}

function isMapType(context: SourceContext, type: Node | undefined, depth = 0): boolean {
  if (
    type?.type !== AST_NODE_TYPES.TSTypeReference ||
    type.typeName.type !== AST_NODE_TYPES.Identifier
  ) {
    return false;
  }
  const { name } = type.typeName;
  return (
    MAP_TYPES.has(name) ||
    (depth < MAX_DEPTH && isMapType(context, aliasedType(context, name, type), depth + 1))
  );
}

function returnTypeOf(context: SourceContext, callee: Node): Node | undefined {
  if (callee.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const definition = findVariable(context, callee, callee.name)?.defs[0];
  const node = definition?.node as Node | undefined;
  if (node?.type === AST_NODE_TYPES.FunctionDeclaration) {
    return node.returnType?.typeAnnotation;
  }
  if (node?.type !== AST_NODE_TYPES.VariableDeclarator) {
    return undefined;
  }
  const written =
    node.id.type === AST_NODE_TYPES.Identifier ? node.id.typeAnnotation?.typeAnnotation : undefined;
  if (written?.type === AST_NODE_TYPES.TSFunctionType) {
    return written.returnType?.typeAnnotation;
  }
  return node.init?.type === AST_NODE_TYPES.ArrowFunctionExpression
    ? node.init.returnType?.typeAnnotation
    : undefined;
}

function isMap(context: SourceContext, node: Node, depth = 0): boolean {
  if (depth > MAX_DEPTH) {
    return false;
  }
  if (node.type === AST_NODE_TYPES.NewExpression) {
    return node.callee.type === AST_NODE_TYPES.Identifier && node.callee.name === 'Map';
  }
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return isMapType(context, returnTypeOf(context, node.callee));
  }
  if (node.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const definition = findVariable(context, node, node.name)?.defs[0];
  const name = definition?.name as TSESTree.Identifier | undefined;
  if (isMapType(context, name?.typeAnnotation?.typeAnnotation)) {
    return true;
  }
  const declared = definition?.node as Node | undefined;
  return (
    declared?.type === AST_NODE_TYPES.VariableDeclarator &&
    declared.id === name &&
    declared.init !== null &&
    isMap(context, declared.init, depth + 1)
  );
}

function keyOfForOf(context: SourceContext, loop: TSESTree.ForOfStatement): Node | undefined {
  const { left, right } = loop;
  const pattern =
    left.type === AST_NODE_TYPES.VariableDeclaration ? left.declarations[0]?.id : undefined;
  return pattern?.type === AST_NODE_TYPES.ArrayPattern && isMap(context, right)
    ? (pattern.elements[0] ?? undefined)
    : undefined;
}

function keyOfForEach(context: SourceContext, callback: Node): Node | undefined {
  const call = callback.parent;
  return callback.type === AST_NODE_TYPES.ArrowFunctionExpression &&
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    call.callee.property.type === AST_NODE_TYPES.Identifier &&
    call.callee.property.name === 'forEach' &&
    isMap(context, call.callee.object)
    ? callback.params[1]
    : undefined;
}

function loopKey(context: SourceContext, { node }: Repeat): Node | undefined {
  return node.type === AST_NODE_TYPES.ForOfStatement
    ? keyOfForOf(context, node)
    : keyOfForEach(context, node);
}

function declarationOf(context: SourceContext, target: Node): Node | undefined {
  return target.type === AST_NODE_TYPES.Identifier
    ? (findVariable(context, target, target.name)?.defs[0]?.name as Node | undefined)
    : undefined;
}

function runsOnce(context: SourceContext, repeat: Repeat, target: Node): boolean {
  const declared = declarationOf(context, target);
  const enclosing = openRepeat(repeat.node);
  return declared !== undefined && (enclosing === undefined || contains(enclosing.node, declared));
}

function isReassigned(context: SourceContext, key: TSESTree.Identifier): boolean {
  const variable = findVariable(context, key, key.name);
  const declared = variable?.defs[0]?.name as Node | undefined;
  return (
    variable?.references.some(
      (reference) => reference.isWrite() && (reference.identifier as Node) !== declared,
    ) === true
  );
}

export function isOncePerMapKey(
  context: SourceContext,
  repeat: Repeat,
  group: { readonly target: Node; readonly key: Node },
): boolean {
  const key = loopKey(context, repeat);
  return (
    key?.type === AST_NODE_TYPES.Identifier &&
    group.key.type === AST_NODE_TYPES.Identifier &&
    findVariable(context, group.key, group.key.name)?.defs[0]?.name === key &&
    !isReassigned(context, group.key) &&
    runsOnce(context, repeat, group.target)
  );
}
