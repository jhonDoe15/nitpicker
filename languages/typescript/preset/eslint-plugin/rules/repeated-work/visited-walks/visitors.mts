import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isIdentifierNamed } from '../../typed/node-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { isFunction, type FunctionNode } from '../../typed/syntax-views.mts';
import { isRecursive } from './recursion.mts';
import { calleeName, functionName, methodName, paramNames } from './walk-sites.mts';

const VISITOR_CALLS = new Set([
  'ancestor',
  'full',
  'fullAncestor',
  'recursive',
  'simple',
  'traverse',
  'walk',
]);

const VISITOR_METHOD = /^(?:visit|enter|exit|preVisit|postVisit|endVisit|leave)(?:[A-Z_$]|$)/u;

const VISITOR_TYPE = /Visitor|Scanner|Walker|BaseListener|TreeListener/u;

export type Visited = { readonly fn: FunctionNode; readonly param: string };

function propertyName(property: TSESTree.Property): string | undefined {
  if (property.computed) {
    return undefined;
  }
  return property.key.type === AST_NODE_TYPES.Identifier ? property.key.name : undefined;
}

function returningFunction(object: TSESTree.ObjectExpression): TSESTree.Node | undefined {
  const holder = object.parent;
  if (holder.type === AST_NODE_TYPES.ArrowFunctionExpression && holder.body === object) {
    return holder;
  }
  if (holder.type !== AST_NODE_TYPES.ReturnStatement) {
    return undefined;
  }
  return ancestorsOf(holder).find(isFunction);
}

function isVisitorArgument(object: TSESTree.ObjectExpression): boolean {
  const holder = object.parent;
  return (
    holder.type === AST_NODE_TYPES.CallExpression &&
    holder.arguments.includes(object) &&
    VISITOR_CALLS.has(String(calleeName(holder)))
  );
}

function isCreateMember(node: TSESTree.Node | undefined): boolean {
  return (
    (node?.type === AST_NODE_TYPES.Property && propertyName(node) === 'create') ||
    (node?.type === AST_NODE_TYPES.MethodDefinition &&
      !node.computed &&
      isIdentifierNamed(node.key, 'create'))
  );
}

function isVisitorObject(object: TSESTree.ObjectExpression): boolean {
  return isVisitorArgument(object) || isCreateMember(returningFunction(object)?.parent);
}

function typeName(node: TSESTree.Node | undefined): string | undefined {
  if (node?.type === AST_NODE_TYPES.Identifier) {
    return node.name;
  }
  return node?.type === AST_NODE_TYPES.MemberExpression &&
    !node.computed &&
    node.property.type === AST_NODE_TYPES.Identifier
    ? node.property.name
    : undefined;
}

function isVisitorClassMethod(fn: FunctionNode): boolean {
  const holder = fn.parent;
  if (
    holder.type !== AST_NODE_TYPES.MethodDefinition ||
    !VISITOR_METHOD.test(methodName(fn) ?? '')
  ) {
    return false;
  }
  const owner = holder.parent.parent;
  const types = [
    owner.superClass ?? undefined,
    ...owner.implements.map((clause) => clause.expression),
  ];
  return types.some((type) => VISITOR_TYPE.test(typeName(type) ?? ''));
}

function isVisitorMethod(fn: FunctionNode): boolean {
  if (isVisitorClassMethod(fn)) {
    return true;
  }
  const property = fn.parent;
  return (
    property.type === AST_NODE_TYPES.Property &&
    property.value === fn &&
    propertyName(property) !== undefined &&
    property.parent.type === AST_NODE_TYPES.ObjectExpression &&
    isVisitorObject(property.parent)
  );
}

export function visitedFunctions(functions: readonly FunctionNode[]): Visited[] {
  return functions.flatMap((fn) => {
    const params = paramNames(fn);
    const [param] = params ?? [];
    if (params === undefined || param === undefined) {
      return [];
    }
    const name = functionName(fn);
    const visited = isVisitorMethod(fn) || (name !== undefined && isRecursive(fn, name, params));
    return visited ? [{ fn, param }] : [];
  });
}
