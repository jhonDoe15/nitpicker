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

export function shownShape({ kind, value, children }: ShapeNode): string {
  const head = value === undefined ? kind : `${kind}=${value}`;
  return children.length === 0 ? head : `${head}(${children.map(shownShape).join(' ')})`;
}
