import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, isNode } from '../../typed/node-views.mts';
import { isFunction, type FunctionNode } from '../../typed/syntax-views.mts';

function isNameSlot(node: TSESTree.Node, key: string): boolean {
  return (
    (node.type === AST_NODE_TYPES.MemberExpression && !node.computed && key === 'property') ||
    (node.type === AST_NODE_TYPES.Property && !node.computed && key === 'key' && !node.shorthand)
  );
}

function childrenOf(node: TSESTree.Node): TSESTree.Node[] {
  return Object.entries(node)
    .filter(([key]) => key !== 'parent' && !isNameSlot(node, key))
    .flatMap(([, value]): unknown[] => (Array.isArray(value) ? value : [value]))
    .filter(isNode);
}

export function nodesUnder(root: TSESTree.Node, intoFunctions: boolean): TSESTree.Node[] {
  const found: TSESTree.Node[] = [];
  const pending: TSESTree.Node[] = [root];
  for (let current = pending.pop(); current !== undefined; current = pending.pop()) {
    found.push(current);
    if (current === root || intoFunctions || !isFunction(current)) {
      pending.push(...childrenOf(current).reverse());
    }
  }
  return found;
}

export function stripped(node: TSESTree.Node): TSESTree.Node {
  switch (node.type) {
    case AST_NODE_TYPES.ChainExpression:
    case AST_NODE_TYPES.TSAsExpression:
    case AST_NODE_TYPES.TSNonNullExpression:
    case AST_NODE_TYPES.TSSatisfiesExpression:
    case AST_NODE_TYPES.TSTypeAssertion:
      return stripped(node.expression);
    default:
      return node;
  }
}

export function isName(node: TSESTree.Node | null | undefined, name: string): boolean {
  return node?.type === AST_NODE_TYPES.Identifier && node.name === name;
}

export function calleeName(call: TSESTree.CallExpression): string | undefined {
  const { callee } = call;
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name;
  }
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.property.type === AST_NODE_TYPES.Identifier
    ? callee.property.name
    : undefined;
}

function classStart(node: TSESTree.Node): number | undefined {
  return ancestorsOf(node).find(
    (ancestor) =>
      ancestor.type === AST_NODE_TYPES.ClassDeclaration ||
      ancestor.type === AST_NODE_TYPES.ClassExpression,
  )?.range[0];
}

export function shownName(name: string): string {
  return name.split('@')[0] ?? name;
}

export function calledName(call: TSESTree.CallExpression): string | undefined {
  const { callee } = call;
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name;
  }
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.object.type === AST_NODE_TYPES.ThisExpression &&
    callee.property.type === AST_NODE_TYPES.Identifier
    ? `this.${callee.property.name}@${String(classStart(call))}`
    : undefined;
}

export function methodName(fn: FunctionNode): string | undefined {
  const holder = fn.parent;
  return holder.type === AST_NODE_TYPES.MethodDefinition &&
    holder.kind === 'method' &&
    holder.value === fn &&
    !holder.computed &&
    holder.key.type === AST_NODE_TYPES.Identifier
    ? holder.key.name
    : undefined;
}

export function functionName(fn: FunctionNode): string | undefined {
  if (fn.type === AST_NODE_TYPES.FunctionDeclaration) {
    return fn.id?.name;
  }
  const method = methodName(fn);
  if (method !== undefined) {
    return `this.${method}@${String(classStart(fn))}`;
  }
  const holder = fn.parent;
  return holder.type === AST_NODE_TYPES.VariableDeclarator &&
    holder.init === fn &&
    holder.id.type === AST_NODE_TYPES.Identifier
    ? holder.id.name
    : undefined;
}

export function paramNames(fn: FunctionNode): string[] | undefined {
  const names = fn.params.map((param) =>
    param.type === AST_NODE_TYPES.Identifier ? param.name : undefined,
  );
  return names.every((name) => name !== undefined) ? names : undefined;
}
