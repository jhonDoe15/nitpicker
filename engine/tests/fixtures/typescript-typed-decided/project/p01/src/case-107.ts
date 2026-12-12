declare function load(): void;
declare function pick(): number;
import { strict as assert } from "node:assert";
import assert2 from "assert";
export function f(n: number, s: string) { assert(n > 3); if (n > 1) return 1; assert2.ok(s === "a"); if (s === "b") return 2; assert2.strictEqual(n, 5); if (n === 4) return 3; return 0; }
