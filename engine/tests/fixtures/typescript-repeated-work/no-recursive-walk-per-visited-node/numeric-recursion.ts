type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;
function gcd(a: number, b: number): number { return b === 0 ? a : gcd(b, a % b); }
export function fib(n: number): number { return n < 2 ? n : fib(n - 1) + fib(n - 2) + gcd(n, 3); }
