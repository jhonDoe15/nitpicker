export function f(xs: X[]) { const out: X[] = []; for (const x of xs) { if (!out.some((q) => q.id === x.id)) out.push({ id: x.id.trim() }); } return out; }
