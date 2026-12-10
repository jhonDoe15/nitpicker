type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
function size(node: Tree): number {
  let total = 1;
  for (const child of node.children) total += size(child);
  return total;
}
export function visit(node: Tree): void {
  if (node.parent?.kind === node.kind) { ts.forEachChild(node, visit); return; }
  use(size(node)); ts.forEachChild(node, visit); }
