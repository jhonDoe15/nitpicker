import { textOf } from '../../../../../shared/values/readers.mts';
import { foldTree } from '../../../../../shared/traversal.mts';
import type { ShapeNode } from '../../../../../shared/near-duplicates/tree-sitter/shape-types.mts';
import type { GoUnit } from '../types/go-types.mts';

function label(node: ShapeNode): string {
  const value = node.value === undefined ? '' : `:${node.value}`;
  const binding =
    node.binding === 'bound' && node.text !== node.value ? `=${textOf(node.value)}` : '';
  return `${node.kind}${value}${binding}`;
}

export function outline(root: ShapeNode): string {
  return foldTree(root, undefined, {
    expand: (node) => node.children.map((child) => [child, undefined] as const),
    combine: (node, _context, parts) =>
      parts.length === 0 ? label(node) : `${label(node)}(${parts.join(' ')})`,
  });
}

export function childAt(node: ShapeNode, index: number): ShapeNode {
  const child = node.children[index];
  if (child === undefined) {
    throw new TypeError(`node ${node.kind} has no child ${String(index)}`);
  }
  return child;
}

export function bodyOf(unit: GoUnit): ShapeNode {
  return childAt(unit.tree, 2);
}

export function statements(unit: GoUnit): string[] {
  return bodyOf(unit).children.map((statement) => outline(statement));
}
