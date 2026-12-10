type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
declare const root: Tree;
export function visit(node: Tree): void { let current: Tree | undefined = root; while (current) { current = current.parent; }
  ts.forEachChild(node, visit); }
