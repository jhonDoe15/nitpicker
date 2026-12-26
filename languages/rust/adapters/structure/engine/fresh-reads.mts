import type { TreeNode } from '../../../../../shared/near-duplicates/tree/tree-types.mts';
import { fieldOf, textsOf } from '../../../../../shared/values/readers.mts';
import { foldTree } from '../../../../../shared/traversal.mts';
import type { FactUnit } from '../../../../../shared/rules/facts/typed/fact-types.mts';

const RANGES = new Set(['..', '..=']);

function isChangingRead(node: TreeNode, changing: ReadonlySet<string>): boolean {
  const name = node.kind === 'this' ? 'self' : node.value;
  const reads = node.kind === 'name' || node.kind === 'this';
  return reads && name !== undefined && changing.has(name);
}

function isFreshAtEveryRead(node: TreeNode, changing: ReadonlySet<string>): boolean {
  if (node.kind === 'call' || (node.kind === 'binary' && RANGES.has(node.value ?? ''))) {
    return true;
  }
  return isChangingRead(node, changing);
}

function marked(root: TreeNode, changing: ReadonlySet<string>): TreeNode {
  return foldTree<TreeNode, undefined, TreeNode>(root, undefined, {
    expand: (node) => node.children.map((child) => [child, undefined]),
    combine: (node, _context, children) =>
      isFreshAtEveryRead(node, changing)
        ? { ...node, children, unstable: true }
        : { ...node, children },
  });
}

export function withFreshReads(unit: FactUnit): FactUnit {
  const changing = new Set(textsOf(fieldOf(unit, 'changing') ?? []));
  return { ...unit, tree: marked(unit.tree, changing) };
}
