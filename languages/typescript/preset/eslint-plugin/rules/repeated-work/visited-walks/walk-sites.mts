import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, childrenExcept } from '../../typed/node-views.mts';
import { isFunction, type FunctionNode } from '../../typed/syntax-views.mts';

function isNameSlot(node: TSESTree.Node, key: string): boolean {
  return (
    (node.type === AST_NODE_TYPES.MemberExpression && !node.computed && key === 'property') ||
    (node.type === AST_NODE_TYPES.Property && !node.computed && key === 'key' && !node.shorthand)
  );
}

function walked(root: TSESTree.Node, descends: (node: TSESTree.Node) => boolean): TSESTree.Node[] {
  const found: TSESTree.Node[] = [root];
  for (const current of found) {
    const children =
      current === root || descends(current) ? childrenExcept(current, isNameSlot) : [];
    for (const child of children) {
      found.push(child);
    }
  }
  return found;
}

export function nodesUnder(root: TSESTree.Node): TSESTree.Node[] {
  return walked(root, () => true);
}

export function nodesOutsideFunctions(root: TSESTree.Node): TSESTree.Node[] {
  return walked(root, (node) => !isFunction(node));
}

const WRAPPERS: ReadonlySet<string> = new Set([
  AST_NODE_TYPES.ChainExpression,
  AST_NODE_TYPES.TSAsExpression,
  AST_NODE_TYPES.TSNonNullExpression,
  AST_NODE_TYPES.TSSatisfiesExpression,
  AST_NODE_TYPES.TSTypeAssertion,
]);

type Wrapper =
  | TSESTree.ChainExpression
  | TSESTree.TSAsExpression
  | TSESTree.TSNonNullExpression
  | TSESTree.TSSatisfiesExpression
  | TSESTree.TSTypeAssertion;

function isWrapper(node: TSESTree.Node): node is Wrapper {
  return WRAPPERS.has(node.type);
}

export function stripped(node: TSESTree.Node): TSESTree.Node {
  const layers: TSESTree.Node[] = [node];
  for (const layer of layers) {
    if (isWrapper(layer)) {
      layers.push(layer.expression);
    }
  }
  return layers.at(-1) ?? node;
}

export function isName(node: TSESTree.Node | undefined, name: string): boolean {
  return node?.type === AST_NODE_TYPES.Identifier && node.name === name;
}

function namedCallee(
  call: TSESTree.CallExpression,
  memberName: (callee: TSESTree.MemberExpression, property: string) => string | undefined,
): string | undefined {
  const { callee } = call;
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name;
  }
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.property.type === AST_NODE_TYPES.Identifier
    ? memberName(callee, callee.property.name)
    : undefined;
}

export function calleeName(call: TSESTree.CallExpression): string | undefined {
  return namedCallee(call, (_callee, property) => property);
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
  return namedCallee(call, (callee, property) =>
    callee.object.type === AST_NODE_TYPES.ThisExpression
      ? `this.${property}@${String(classStart(call))}`
      : undefined,
  );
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
