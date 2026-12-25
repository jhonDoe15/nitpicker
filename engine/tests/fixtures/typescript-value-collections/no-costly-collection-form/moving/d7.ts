export function f(xs: X[], rows: Row[]) { for (const x of xs) { for (const r of rows) { if (r.owner === x.from) { r.owner = x.to; } } } }
