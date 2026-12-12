type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
type Bin = { left?: Bin; right?: Bin; parent?: Bin };
function count(node: Bin | undefined): number { return node ? 1 + count(node.left) + count(node.right) : 0; }
export function visit(node: Bin): void { use(count(node)); if (node.left) visit(node.left); }
