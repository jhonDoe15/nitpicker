export function f(xs: X[]) { const out: O[] = []; for (const x of xs) { if (!out.some((q) => q.id === x.id)) out.push({ id: x.id, ...x.extra }); } return out; }
