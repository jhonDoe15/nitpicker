import { present } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';

function textOf({ children, ...fields }: TreeNode, texts: ReadonlyMap<TreeNode, string>): string {
  let inner = '';
  for (const child of children) {
    inner += `${inner === '' ? '' : ','}${present(texts.get(child))}`;
  }
  return `${JSON.stringify(fields).slice(0, -1)},"children":[${inner}]}`;
}

function walked(tree: TreeNode): string {
  const nodes = [tree];
  for (const node of nodes) {
    for (const child of node.children) {
      nodes.push(child);
    }
  }
  const texts = new Map<TreeNode, string>();
  for (const node of nodes.toReversed()) {
    texts.set(node, textOf(node, texts));
  }
  return present(texts.get(tree));
}

export function treeLine(tree: TreeNode): string {
  try {
    return JSON.stringify(tree);
  } catch (error) {
    if (!(error instanceof RangeError)) {
      throw error;
    }
    return walked(tree);
  }
}
