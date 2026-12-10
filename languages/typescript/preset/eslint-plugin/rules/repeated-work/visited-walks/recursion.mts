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

function rootOf(node: TSESTree.Node): TSESTree.Node {
  let current = stripped(node);
  for (;;) {
    if (current.type === AST_NODE_TYPES.MemberExpression) {
      current = stripped(current.object);
    } else if (
      current.type === AST_NODE_TYPES.CallExpression &&
      current.callee.type === AST_NODE_TYPES.MemberExpression
    ) {
      current = stripped(current.callee.object);
    } else {
      return current;
    }
  }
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

function childNames(nodes: readonly TSESTree.Node[], first: string): Set<string> {
  const names = new Set<string>();
  for (const node of nodes) {
    if (node.type === AST_NODE_TYPES.ForOfStatement && isPartOrWhole(node.right, first)) {
      const name = declaredName(node.left);
      if (name !== undefined) {
        names.add(name);
      }
    } else if (
      node.type === AST_NODE_TYPES.VariableDeclarator &&
      node.id.type === AST_NODE_TYPES.Identifier &&
      node.init !== null &&
      isPart(node.init, first)
    ) {
      names.add(node.id.name);
    } else if (
      isFunction(node) &&
      node.parent.type === AST_NODE_TYPES.CallExpression &&
      node.parent.arguments.some((argument) => argument === node) &&
      node.parent.callee.type === AST_NODE_TYPES.MemberExpression &&
      isPartOrWhole(node.parent.callee.object, first)
    ) {
      for (const param of node.params) {
        if (param.type === AST_NODE_TYPES.Identifier) {
          names.add(param.name);
        }
      }
    }
  }
  return names;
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
  const nodes = nodesUnder(fn.body, true);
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
