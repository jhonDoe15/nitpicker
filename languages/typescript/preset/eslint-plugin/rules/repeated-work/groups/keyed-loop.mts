import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, type SourceContext } from '../../analysis/constant-resolution.mts';
import { contains } from '../../typed/node-views.mts';
import { openRepeat, type Repeat } from '../support/loop-invariance.mts';

type Node = TSESTree.Node;
type Definition = TSESLint.Scope.Definition;

const MAP_TYPES = new Set(['Map', 'ReadonlyMap']);
const MAX_DEPTH = 4;

function aliasedType(context: SourceContext, name: string, from: Node): Node | undefined {
  const definition: Node | undefined = findVariable(context, from, name)?.defs[0]?.node;
  return definition?.type === AST_NODE_TYPES.TSTypeAliasDeclaration
    ? definition.typeAnnotation
    : undefined;
}

function typeNameOf(type: Node | undefined): TSESTree.Identifier | undefined {
  return type?.type === AST_NODE_TYPES.TSTypeReference &&
    type.typeName.type === AST_NODE_TYPES.Identifier
    ? type.typeName
    : undefined;
}

function isMapType(context: SourceContext, type: Node | undefined): boolean {
  const names = [typeNameOf(type)];
  for (const name of names) {
    if (name === undefined) {
      return false;
    }
    if (MAP_TYPES.has(name.name)) {
      return true;
    }
    if (names.length <= MAX_DEPTH) {
      names.push(typeNameOf(aliasedType(context, name.name, name)));
    }
  }
  return false;
}

function declaratorReturnType({ id, init }: TSESTree.VariableDeclarator): Node | undefined {
  const written =
    id.type === AST_NODE_TYPES.Identifier ? id.typeAnnotation?.typeAnnotation : undefined;
  if (written?.type === AST_NODE_TYPES.TSFunctionType) {
    return written.returnType?.typeAnnotation;
  }
  return init?.type === AST_NODE_TYPES.ArrowFunctionExpression
    ? init.returnType?.typeAnnotation
    : undefined;
}

function returnTypeOf(context: SourceContext, callee: Node): Node | undefined {
  if (callee.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const node: Node | undefined = findVariable(context, callee, callee.name)?.defs[0]?.node;
  if (node?.type === AST_NODE_TYPES.FunctionDeclaration) {
    return node.returnType?.typeAnnotation;
  }
  return node?.type === AST_NODE_TYPES.VariableDeclarator ? declaratorReturnType(node) : undefined;
}

function buildsMap(context: SourceContext, node: Node): boolean {
  if (node.type === AST_NODE_TYPES.NewExpression) {
    return node.callee.type === AST_NODE_TYPES.Identifier && node.callee.name === 'Map';
  }
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    isMapType(context, returnTypeOf(context, node.callee))
  );
}

function isTypedMap(context: SourceContext, name: Node | undefined): boolean {
  return (
    name?.type === AST_NODE_TYPES.Identifier &&
    isMapType(context, name.typeAnnotation?.typeAnnotation)
  );
}

function initializerOf(definition: Definition | undefined): Node | undefined {
  const node: Node | undefined = definition?.node;
  return node?.type === AST_NODE_TYPES.VariableDeclarator && node.id === definition?.name
    ? (node.init ?? undefined)
    : undefined;
}

function isMap(context: SourceContext, start: Node): boolean {
  const values = [start];
  for (const value of values) {
    if (buildsMap(context, value)) {
      return true;
    }
    const definition =
      value.type === AST_NODE_TYPES.Identifier
        ? findVariable(context, value, value.name)?.defs[0]
        : undefined;
    if (isTypedMap(context, definition?.name)) {
      return true;
    }
    const init = initializerOf(definition);
    if (init !== undefined && values.length <= MAX_DEPTH) {
      values.push(init);
    }
  }
  return false;
}

function keyOfForOf(context: SourceContext, loop: TSESTree.ForOfStatement): Node | undefined {
  const { left, right } = loop;
  const pattern =
    left.type === AST_NODE_TYPES.VariableDeclaration ? left.declarations[0].id : undefined;
  return pattern?.type === AST_NODE_TYPES.ArrayPattern && isMap(context, right)
    ? [pattern.elements[0]].find((element) => element !== null)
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
    ? findVariable(context, target, target.name)?.defs[0]?.name
    : undefined;
}

function runsOnce(context: SourceContext, repeat: Repeat, target: Node): boolean {
  const declared = declarationOf(context, target);
  const enclosing = openRepeat(repeat.node);
  return declared !== undefined && (enclosing === undefined || contains(enclosing.node, declared));
}

function isReassigned(context: SourceContext, key: TSESTree.Identifier): boolean {
  const variable = findVariable(context, key, key.name);
  const declared = variable?.defs[0]?.name;
  return (
    variable?.references.some(
      (reference) => reference.isWrite() && reference.identifier !== declared,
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
