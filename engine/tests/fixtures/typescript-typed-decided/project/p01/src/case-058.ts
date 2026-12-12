export function f(n: number) { if (n > 5) { return () => (n > 3 ? 1 : 0); } return null; }
