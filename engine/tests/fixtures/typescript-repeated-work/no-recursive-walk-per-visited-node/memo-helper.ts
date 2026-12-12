type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
const sizes = new Map<Tree, number>();
function size(node: Tree): number {
  const known = sizes.get(node); if (known !== undefined) return known;
  let total = 1; for (const child of node.children) total += size(child);
  sizes.set(node, total); return total; }
export function visit(node: Tree): void { use(size(node)); ts.forEachChild(node, visit); }
