type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
export function visit(node: Tree): void {
  let depth = 0;
  for (let current = node.parent; current !== undefined; current = current.parent) depth += 1;
  use(depth); ts.forEachChild(node, visit); }
