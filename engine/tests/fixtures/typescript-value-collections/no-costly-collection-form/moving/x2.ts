const PUBLIC = 'public'; export function f(names: string[], m: M) { for (const n of names) { for (const c of m.all) { if (c.visibility === PUBLIC) add(n, c); } } }
