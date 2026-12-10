type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
function size(node: Tree): number {
  let total = 1;
  for (const child of node.children) total += size(child);
  return total;
}
declare function traverse(ast: Tree, visitor: object): void;
export function run(ast: Tree): void { traverse(ast, { enter(path: { node: Tree }) { use(size(path.node)); } }); }
