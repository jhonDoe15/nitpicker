export function f(o: { n: number }) { if (o.n > 5) { return () => (o.n > 3 ? 1 : 0); } return null; }
