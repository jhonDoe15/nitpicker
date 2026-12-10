import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunction, type FunctionNode } from '../../typed/syntax-views.mts';
import { calledName, calleeName, isName, nodesUnder, stripped } from './walk-sites.mts';

const WALK_CALLS = new Set([
  'forEach',
  'forEachChild',
  'map',
  'traverse',
  'visitEachChild',
  'visitNodes',
  'walk',
]);

function innerOf(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return node.object;
  }
  return node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression
    ? node.callee.object
    : undefined;
}

function rootOf(node: TSESTree.Node): TSESTree.Node {
  const chain: TSESTree.Node[] = [stripped(node)];
  for (const link of chain) {
    const inner = innerOf(link);
    if (inner !== undefined) {
      chain.push(stripped(inner));
    }
  }
  return chain.at(-1) ?? node;
}

function isPart(node: TSESTree.Node, first: string): boolean {
  const plain = stripped(node);
  return plain.type !== AST_NODE_TYPES.Identifier && isName(rootOf(plain), first);
}

function isPartOrWhole(node: TSESTree.Node, first: string): boolean {
  return isName(stripped(node), first) || isPart(node, first);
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
    WALK_CALLS.has(calleeName(call) ?? '') &&
    call.arguments.some((argument) => isName(argument, name)) &&
    ((head !== undefined && isName(stripped(head), first)) ||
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
    const plain = head === undefined ? undefined : stripped(head);
    const intoChild =
      plain !== undefined &&
      (isPart(plain, first) ||
        (plain.type === AST_NODE_TYPES.Identifier && children.has(plain.name)));
    return (calledName(node) === name && intoChild) || passesItself(node, name, first);
  });
}
