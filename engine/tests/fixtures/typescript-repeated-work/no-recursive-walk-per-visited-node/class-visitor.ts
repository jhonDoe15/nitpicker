type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
declare class TreeVisitor {}
export class Printer extends TreeVisitor { visitBinary(node: Tree): void { use(this.size(node)); }
  size(node: Tree): number { return node.children.reduce((sum, child) => sum + this.size(child), 1); } }
export class Plain { visitBinary(node: Tree): void { use(this.size(node)); }
  size(node: Tree): number { return node.children.reduce((sum, child) => sum + this.size(child), 1); } }
