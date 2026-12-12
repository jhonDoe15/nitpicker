export function f(x: { a: number }, y: { reset(): boolean }) { return x.a === 1 && y.reset() && x.a !== 1; }
