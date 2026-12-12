type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
export function visit(node: Tree): void {
  let current: Tree | undefined = node;
  while (current && current.kind !== "fn") { current = current.parent; }
  use(current); ts.forEachChild(node, visit); }
