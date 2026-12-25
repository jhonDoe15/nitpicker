export function f(xs: X[], rows: IterableIterator<Row>) { for (const x of xs) for (const r of rows) { if (r.id === x.id) { use(r); break; } } }
