type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
function drain(node: Tree, left: number): void { if (left > 0) drain(node, left - 1); }
export function visit(node: Tree): void { drain(node, 3); ts.forEachChild(node, visit); }
