export function f(xs: X[]) { let out: O[] = []; for (const x of xs) { if (out.some((q) => q.id === x.id)) out = out.filter((q) => q.id !== x.id); out.push({ id: x.id }); } return out; }
