type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
function size(node: Tree): number { return size(node); }
export function visit(node: Tree): void { use(size(node)); ts.forEachChild(node, visit); }
