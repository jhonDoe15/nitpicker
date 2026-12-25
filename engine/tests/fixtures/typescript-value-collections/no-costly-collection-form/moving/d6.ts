export function f(xs: X[], rows: Row[]) { for (const x of xs) { const r = rows.find((q) => q.id === x.from); if (r) r.id = x.to; } }
