export function f(n: number) { let m = n; m = n + 1; if (m > 5) { return () => (m > 3 ? 1 : 0); } return null; }
