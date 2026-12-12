type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
export const rule = { create() { return {
  Identifier(node: Tree) { let current: Tree | undefined = node; let depth = 0;
    while (current) { depth += 1; current = current.parent; } use(depth); } }; } };
