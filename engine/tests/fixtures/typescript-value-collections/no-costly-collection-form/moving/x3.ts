const PUBLIC = 'public'; export function f(names: string[], cs: C[]) { return names.map((n) => cs.filter((c) => c.visibility === PUBLIC)); }
