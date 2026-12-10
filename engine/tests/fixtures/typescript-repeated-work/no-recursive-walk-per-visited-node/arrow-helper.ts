type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
const size = (node: Tree): number => node.children.reduce((sum, child) => sum + size(child), 1);
export function visit(node: Tree): void { use(size(node)); node.children.forEach(visit); }
