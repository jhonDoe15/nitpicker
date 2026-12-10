type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
function size(node: Tree): number {
  let total = 1;
  for (const child of node.children) total += size(child);
  return total;
}
namespace other { export function size(node: Tree): number { return node.children.length + size(node); } }
export function visit(node: Tree): void { use(size(node)); ts.forEachChild(node, visit); use(other); }
