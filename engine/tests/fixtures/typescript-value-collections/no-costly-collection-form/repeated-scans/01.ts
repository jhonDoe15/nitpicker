export function f(xs: string[], rs: R[], o: R) { for (const x of xs) { use(x, rs.filter((r) => r.id === o.id)); } }
declare function use(a: unknown, b: unknown): void;
type R = { id: string };