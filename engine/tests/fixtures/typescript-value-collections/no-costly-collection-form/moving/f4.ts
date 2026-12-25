export function f(xs: X[]) { const out: O[] = []; for (const x of xs.slice(0, 4)) { if (!out.some((q) => q.id === x.id)) out.push({ id: x.id }); } return out; }
