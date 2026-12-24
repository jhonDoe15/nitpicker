import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isIdentifierNamed, receiverOfChain } from '../../typed/node-views.mts';
import {
  isFunction,
  TYPE_WRAPPERS,
  unwrapOf,
  type FunctionNode,
} from '../../typed/syntax-views.mts';
import { calledName, calleeName, nodesUnder } from './walk-sites.mts';

const WALK_CALLS = new Set([
  'forEach',
  'forEachChild',
  'map',
  'traverse',
  'visitEachChild',
  'visitNodes',
  'walk',
]);

function rootOf(node: TSESTree.Node): TSESTree.Node {
  let root = unwrapOf(node, TYPE_WRAPPERS);
  const chain = [root];
  for (const link of chain) {
    const inner = receiverOfChain(link);
    if (inner !== undefined) {
      root = unwrapOf(inner, TYPE_WRAPPERS);
      chain.push(root);
    }
  }
  return root;
}

function isPart(node: TSESTree.Node, first: string): boolean {
  const plain = unwrapOf(node, TYPE_WRAPPERS);
  return plain.type !== AST_NODE_TYPES.Identifier && isIdentifierNamed(rootOf(plain), first);
}

function isPartOrWhole(node: TSESTree.Node, first: string): boolean {
  return isIdentifierNamed(unwrapOf(node, TYPE_WRAPPERS), first) || isPart(node, first);
}

function declaredName(node: TSESTree.Node): string | undefined {
  if (node.type === AST_NODE_TYPES.Identifier) {
    return node.name;
  }
  const [declarator] = node.type === AST_NODE_TYPES.VariableDeclaration ? node.declarations : [];
  return declarator?.id.type === AST_NODE_TYPES.Identifier ? declarator.id.name : undefined;
}

function loopNames(node: TSESTree.Node, first: string): string[] {
  const name =
    node.type === AST_NODE_TYPES.ForOfStatement && isPartOrWhole(node.right, first)
      ? declaredName(node.left)
      : undefined;
  return name === undefined ? [] : [name];
}

function declaratorNames(node: TSESTree.Node, first: string): string[] {
  return node.type === AST_NODE_TYPES.VariableDeclarator &&
    node.id.type === AST_NODE_TYPES.Identifier &&
    node.init !== null &&
    isPart(node.init, first)
    ? [node.id.name]
    : [];
}

function callbackNames(node: TSESTree.Node, first: string): string[] {
  if (
    !isFunction(node) ||
    node.parent.type !== AST_NODE_TYPES.CallExpression ||
    !node.parent.arguments.some((argument) => argument === node) ||
    node.parent.callee.type !== AST_NODE_TYPES.MemberExpression ||
    !isPartOrWhole(node.parent.callee.object, first)
  ) {
    return [];
  }
  return node.params.flatMap((param) =>
    param.type === AST_NODE_TYPES.Identifier ? [param.name] : [],
  );
}

function childNames(nodes: readonly TSESTree.Node[], first: string): Set<string> {
  return new Set(
    nodes.flatMap((node) => [
      ...loopNames(node, first),
      ...declaratorNames(node, first),
      ...callbackNames(node, first),
    ]),
  );
}

function passesItself(call: TSESTree.CallExpression, name: string, first: string): boolean {
  const [head] = call.arguments;
  const { callee } = call;
  return (
    WALK_CALLS.has(String(calleeName(call))) &&
    call.arguments.some((argument) => isIdentifierNamed(argument, name)) &&
    ((head !== undefined && isIdentifierNamed(unwrapOf(head, TYPE_WRAPPERS), first)) ||
      (callee.type === AST_NODE_TYPES.MemberExpression && isPartOrWhole(callee.object, first)))
  );
}

export function isRecursive(fn: FunctionNode, name: string, params: readonly string[]): boolean {
  const [first] = params;
  if (first === undefined) {
    return false;
  }
  const nodes = nodesUnder(fn.body);
  const children = childNames(nodes, first);
  return nodes.some((node) => {
    if (node.type !== AST_NODE_TYPES.CallExpression) {
      return false;
    }
    const [head] = node.arguments;
    const plain = head === undefined ? undefined : unwrapOf(head, TYPE_WRAPPERS);
    const intoChild =
      plain !== undefined &&
      (isPart(plain, first) ||
        (plain.type === AST_NODE_TYPES.Identifier && children.has(plain.name)));
    return (calledName(node) === name && intoChild) || passesItself(node, name, first);
  });
}
