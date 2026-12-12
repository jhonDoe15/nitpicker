import assert from "node:assert"; export function f(n: number) { assert.ok(n > 0); return n <= 0 ? 1 : 2; }
