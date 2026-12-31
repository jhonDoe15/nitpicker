import { rebuild } from '../nodes.mts';
import type { TreeNode } from '../tree-types.mts';

function nodeJson(node: TreeNode, children: readonly string[]): string {
  const fields = JSON.stringify({ ...node, children: undefined }).slice(0, -1);
  const [first = '', ...others] = children;
  return `${fields},"children":[${others.reduce((left, right) => `${left},${right}`, first)}]}`;
}

/** The tree as `JSON.stringify` writes it, also one that nests too deep for the stack of `JSON.stringify`. */
export function treeJson(tree: TreeNode): string {
  try {
    return JSON.stringify(tree);
  } catch (error) {
    if (error instanceof RangeError) {
      return rebuild<TreeNode, string>(tree, nodeJson);
    }
    throw error;
  }
}
