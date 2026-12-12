type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
function label(node: Tree): string { return node.text.trim(); }
export function visit(node: Tree): void { use(label(node)); ts.forEachChild(node, visit); }
