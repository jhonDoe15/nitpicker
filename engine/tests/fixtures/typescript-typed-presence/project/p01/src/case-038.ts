export function f(x: [string, "" | "a" | undefined][]) { return x.filter(([, value]) => value); }
