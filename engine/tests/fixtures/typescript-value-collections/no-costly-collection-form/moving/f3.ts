export function f(xs: X[]) { const out: O[] = []; for (const x of xs) { const prev = out.find((q) => q.id === x.id); out.push({ id: x.id, prev }); } return out; }
