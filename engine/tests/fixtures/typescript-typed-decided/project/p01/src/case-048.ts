import assert from "node:assert"; export function f(n: number) { assert.strictEqual(n, 5); return n > 3 ? 1 : 2; }
