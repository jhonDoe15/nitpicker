type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
export function visit(node: Tree | undefined): void {
  let up = node; let n = 0; while (up != null) { n++; up = up.parent; } use(n);
  node?.children.forEach(visit); }
