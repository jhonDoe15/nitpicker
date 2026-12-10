function before(a: string, b: string) { return a < b; } export function f(x: string, y: string, z: string) { if (!before(x, y)) return 0; return before(x, z) ? 1 : 2; }
