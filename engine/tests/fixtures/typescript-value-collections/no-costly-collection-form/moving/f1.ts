export function f(xs: X[]) { const out: X[] = []; for (const x of xs) { const o = out.find((q) => q.id === x.id); if (o) { o.id = x.next; } else out.push({ id: x.id }); } return out; }
