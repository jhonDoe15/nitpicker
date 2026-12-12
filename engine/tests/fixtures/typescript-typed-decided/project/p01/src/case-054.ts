export function f(n: number) { if (n > 5) { n = 1; } return () => (n > 3 ? 1 : 0); }
