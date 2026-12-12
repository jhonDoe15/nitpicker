type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
export function visit(node: Tree): void {
  let current: Tree | undefined = node;
  while (current) { if (current.kind === "fn") break; current = current.parent; }
  ts.forEachChild(node, visit); }
