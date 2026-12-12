type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
function size(node: Tree): number {
  let total = 1;
  for (const child of node.children) total += size(child);
  return total;
}
function depth(node: Tree): number { return 1 + Math.max(0, ...node.children.map((child) => depth(child))); }
export function visit(node: Tree): void { use(depth(node)); use(size(node)); ts.forEachChild(node, visit); }
