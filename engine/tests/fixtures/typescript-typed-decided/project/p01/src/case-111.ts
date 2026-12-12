declare function load(): void;
declare function pick(): number;
export function f(a: boolean, b: boolean, n: number) { const ok = !!a; if (a) { return Boolean(a) ? 1 : 2; } if (!a) { const c = !!a && b; return c; } return n > 1 ? (n > 0 ? 1 : 2) : !!(n > 1); }
