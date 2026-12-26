import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../../../typed/node-views.mts';
import { depthFirst } from '../../../../../../../../../shared/traversal.mts';
import { ancestorsOf } from '../../../../analysis/ancestry/ancestry.mts';
import {
  astChildren,
  functionName,
  isCloseName,
  isFunctionNode,
  unwrapExpression,
} from '../../../scope/close-scopes.mts';
import { isOnRejectionPath } from '../../cache-bindings.mts';

const TEST_RESET = /for_?tests?(?:ing)?$/iu;

function ownCallee(call: TSESTree.CallExpression): string | undefined {
  const callee = unwrapExpression(call.callee);
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name;
  }
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.type === AST_NODE_TYPES.ThisExpression &&
    !callee.computed
    ? nameOf(callee.property)
    : undefined;
}

function runsOnRejection(container: TSESTree.Node, names: readonly string[]): boolean {
  return [...depthFirst(container, astChildren)].some(
    (node) =>
      node.type === AST_NODE_TYPES.CallExpression &&
      names.includes(String(ownCallee(node))) &&
      isOnRejectionPath(node),
  );
}

function heldName(node: TSESTree.Node): string | undefined {
  return nameOf(node.type === AST_NODE_TYPES.MemberExpression ? node.property : node);
}

function storesToo(removal: TSESTree.Node): boolean {
  const nodes = ancestorsOf(removal)
    .filter(isFunctionNode)
    .slice(0, 1)
    .flatMap((fn) => [...depthFirst<TSESTree.Node>(fn, astChildren)]);
  return nodes.some(
    (node) =>
      node.type === AST_NODE_TYPES.MemberExpression &&
      nameOf(node.property) === 'set' &&
      heldName(node.object) === heldName(removal),
  );
}

export function removesOnlyAtTheEnd(removal: TSESTree.Node, container: TSESTree.Node): boolean {
  const names = ancestorsOf(removal)
    .filter(isFunctionNode)
    .map(functionName)
    .filter((name) => name !== undefined);
  return (
    !storesToo(removal) &&
    names.some((name) => isCloseName(name) || TEST_RESET.test(name)) &&
    !runsOnRejection(container, names)
  );
}
