export function f(xs: X[], rows: Row[]) { for (const x of xs) { for (const r of rows) { if (r.id !== x.id && r.name === x.name) use(r); } } }
