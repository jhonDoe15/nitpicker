declare function load(): void;
declare function pick(): number;
export function f(a: { v?: string }, n: number) { return a.v && n > 1 ? (n > 0 && !!a.v) : Boolean(n > 1 && a.v); }
