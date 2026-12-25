export function f(xs: X[], rows: Row[], it: It) { for (const x of xs) use(rows.find((r) => r.id === it.next(x))); }
