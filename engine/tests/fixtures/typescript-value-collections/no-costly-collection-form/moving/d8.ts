export function f(xs: X[], rows: Row[]) { for (const x of xs) { const r = rows.find((q) => q.id === x.id && q.used === x.off); if (r) r.used = true; } }
