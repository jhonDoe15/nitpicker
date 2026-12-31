import { present } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';

/** A node's text up to the children, which follow it. */
function opening({ children, ...fields }: TreeNode): string {
  return `${JSON.stringify(fields).slice(0, -1)},"children":[`;
}

function walked(tree: TreeNode): string {
  const parts: string[] = [];
  const pending: (TreeNode | string)[] = [tree];
  for (let next = pending.pop(); next !== undefined; next = pending.pop()) {
    if (typeof next === 'string') {
      parts.push(next);
      continue;
    }
    parts.push(opening(next));
    pending.push(']}');
    for (let at = next.children.length - 1; at >= 0; at -= 1) {
      pending.push(present(next.children[at]));
      if (at > 0) {
        pending.push(',');
      }
    }
  }
  return parts.join('');
}

/** The tree as one line of JSON, also when it is too deep for `JSON.stringify`, which walks it on the stack. */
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
