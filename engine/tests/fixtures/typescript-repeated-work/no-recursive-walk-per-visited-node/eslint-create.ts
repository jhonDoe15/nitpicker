type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
function size(node: Tree): number {
  let total = 1;
  for (const child of node.children) total += size(child);
  return total;
}
export const rule = { create() { return {
  BinaryExpression(node: Tree) { use(size(node)); }, Literal(node: Tree) { use(node.text); } }; } };
