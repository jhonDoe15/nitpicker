export function f(n: number, g: () => void) { let m = n; if (m > 5) { g(); } return () => { m = n; return m > 3 ? 1 : 0; }; }
