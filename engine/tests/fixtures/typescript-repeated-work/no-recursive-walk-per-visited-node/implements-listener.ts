type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
interface TreeListener { enterCall(node: Tree): void }
export class Counter implements TreeListener { total = 0; enterCall(node: Tree): void { this.total += this.count(node); }
  count(node: Tree): number { let n = 1; node.children.forEach((child) => { n += this.count(child); }); return n; } }
