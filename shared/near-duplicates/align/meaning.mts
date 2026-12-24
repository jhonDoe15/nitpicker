import { addToGroup } from '../../lists/lists.mts';
import { nodesOf } from '../tree/nodes.mts';
import type { TreeNode } from '../tree/tree-types.mts';

const UNPLACED = '?';
const MODULE_PREFIX = /^(?:[a-z_]\w*::)+/u;

export type Meant = Pick<TreeNode, 'value' | 'item'>;

function sameWord(word: string, other: string | undefined): boolean {
  return word === other || word.startsWith(UNPLACED) || other?.startsWith(UNPLACED) === true;
}

function sameWords(left: string, right: string): boolean {
  const words = left.split(' ');
  const others = right.split(' ');
  return (
    words.length === others.length && words.every((word, index) => sameWord(word, others[index]))
  );
}

export function sameMeaning(left: Meant, right: Meant): boolean {
  if (left.item === undefined || right.item === undefined) {
    return left.value === right.value;
  }
  return (
    left.item === right.item || (left.value === right.value && sameWords(left.item, right.item))
  );
}

function ownName({ kind, value = '' }: TreeNode): string {
  return kind === 'name' ? value.replace(MODULE_PREFIX, '') : value;
}

export function isUnlike(left: TreeNode, right: TreeNode): boolean {
  return (
    left.item !== undefined &&
    right.item !== undefined &&
    ownName(left) === ownName(right) &&
    !sameWords(left.item, right.item)
  );
}

function placedNodes(root: TreeNode): TreeNode[] {
  return nodesOf(root).filter(({ item }) => item !== undefined);
}

export function namesUnlikeItems([left, right]: readonly [TreeNode, TreeNode]): boolean {
  const placed = new Map<string, TreeNode[]>();
  for (const node of placedNodes(left)) {
    addToGroup(placed, ownName(node), node);
  }
  return placedNodes(right).some((node) => {
    const others = placed.get(ownName(node)) ?? [];
    return others.length > 0 && others.every((other) => isUnlike(node, other));
  });
}

function signatureOf({ children }: TreeNode): TreeNode {
  return { kind: 'signature', children: children.slice(0, 2) };
}

type Side = { readonly tree: TreeNode };

export function withLikeSignatures<Pair extends readonly [Side, Side]>(
  pairs: readonly Pair[],
): Pair[] {
  return pairs.filter(
    ([left, right]) => !namesUnlikeItems([signatureOf(left.tree), signatureOf(right.tree)]),
  );
}
