declare function load(): void;
declare function pick(): number;
function check(v: unknown): asserts v { if (!v) throw new Error(); }
function isOk(v: boolean): asserts v is true {}
export function f(n: number, b: boolean) { check(n > 3); if (n > 2) return 1; isOk(b); if (b) return 2; return 0; }
