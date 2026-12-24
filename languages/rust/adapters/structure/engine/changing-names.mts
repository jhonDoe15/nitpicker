import type { TreeNode } from '../../../../../shared/near-duplicates/tree/tree-types.mts';
import { fieldOf, textsOf } from '../../../../../shared/values/readers.mts';
import type { FactUnit } from '../../../../../shared/rules/facts/typed/fact-types.mts';

function marked(node: TreeNode, changing: ReadonlySet<string>): TreeNode {
  const name = node.kind === 'this' ? 'self' : node.value;
  const reads = node.kind === 'name' || node.kind === 'this';
  const children = node.children.map((child) => marked(child, changing));
  return reads && name !== undefined && changing.has(name)
    ? { ...node, children, unstable: true }
    : { ...node, children };
}

export function withChangingNames(unit: FactUnit): FactUnit {
  const changing = new Set(textsOf(fieldOf(unit, 'changing') ?? []));
  return changing.size === 0 ? unit : { ...unit, tree: marked(unit.tree, changing) };
}
