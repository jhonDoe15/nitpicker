type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
function size(node: Tree): number { const first = node.children[0]; return first ? 1 + size(first) : 1; }
declare class TreeVisitor {}
export class Printer extends TreeVisitor { leave(node: Tree): void { use(size(node)); } }
