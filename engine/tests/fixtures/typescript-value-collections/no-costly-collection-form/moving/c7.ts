export function f(xs: X[], us: U[]) { for (const x of xs) { const u = us.find((v) => v.id === x.id); if (!u) continue; use(u); } }
