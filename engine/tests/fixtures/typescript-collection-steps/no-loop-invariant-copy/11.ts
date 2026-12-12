export function f(xs: Row[], lines: string[]) { for (const x of xs) { const [a] = [...lines]; use(a, x); } }
declare function use(a: unknown, x: Row): void;