type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
function size(node: Tree): number {
  let total = 1;
  for (const child of node.children) total += size(child);
  return total;
}
declare function walk(ast: Tree, visitor: object): void;
export function run(ast: Tree): void { walk(ast, { enter(this: { skip(): void }, node: Tree) { use(size(node)); this.skip(); } }); }
