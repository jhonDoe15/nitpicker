import type { ShapeNode } from '../jvm-types.mts';
import type { NearFinding } from './engine-views.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';

export function holes(finding: NearFinding): (string | undefined)[][] {
  return finding.parameters.map(({ kind, a, b }) => [kind, a.text ?? a.value, b.text ?? b.value]);
}

export function shapeNodesOf(tree: ShapeNode): ShapeNode[] {
  const pending = [tree];
  for (const node of pending) {
    appendAll(pending, node.children);
  }
  return pending;
}

export function shownShape(tree: ShapeNode): string {
  const shown = new Map<ShapeNode, string>();
  for (const node of shapeNodesOf(tree).toReversed()) {
    const { kind, value, children } = node;
    const head = value === undefined ? kind : `${kind}=${value}`;
    const inner = children.map((child) => shown.get(child)).join(' ');
    shown.set(node, children.length === 0 ? head : `${head}(${inner})`);
  }
  return String(shown.get(tree));
}
