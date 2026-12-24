import { listNames } from '../../messages/messages.mts';
import { isBound, isTypeSlot } from '../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../near-duplicates/tree/tree-types.mts';
import { depthFirst } from '../../traversal.mts';
import type { NearHole, NearSide } from './near-types.mts';

const DECLARING = new Set(['declare', 'foreach', 'parameter']);

function childrenOf(node: TreeNode): readonly TreeNode[] {
  return node.children.filter((_, index) => !isTypeSlot(node, index));
}

function nodesOf(tree: TreeNode): TreeNode[] {
  return [...depthFirst(tree, childrenOf)];
}

function boundNames(tree: TreeNode): string[] {
  return nodesOf(tree).flatMap((node) => (isBound(node) ? [node.value] : []));
}

function declaredTarget(node: TreeNode): TreeNode | undefined {
  if (DECLARING.has(node.kind)) {
    return node.children[1];
  }
  return node.kind === 'statement' && node.value === 'catch' ? node.children[0] : undefined;
}

function declaredWithin(value: TreeNode): string[] {
  return nodesOf(value).flatMap((node) => {
    const target = declaredTarget(node);
    return target === undefined ? [] : boundNames(target);
  });
}

function parameterNames(tree: TreeNode): string[] {
  const list = tree.kind === 'function' ? tree.children[1] : undefined;
  return list === undefined ? [] : boundNames(list);
}

function unreachableNames(holes: readonly NearHole[], copy: NearSide): string[] {
  const callerHas = new Set(parameterNames(copy.tree));
  return holes.flatMap(({ a, b }) => {
    const value = copy.side === 0 ? a : b;
    const own = new Set(declaredWithin(value));
    return boundNames(value).filter((name) => !(own.has(name) || callerHas.has(name)));
  });
}

export function localValueAdvice(
  parameters: readonly NearHole[],
  copies: readonly NearSide[],
): string {
  const passable = parameters.filter((hole) => hole.passable);
  const names = [...new Set(copies.flatMap((copy) => unreachableNames(passable, copy)))];
  return names.length === 0
    ? ''
    : ` Pass the value that reads ${listNames(names)} as a function, ` +
        'because only the extracted function has it.';
}
