export function f(gs: G[], users: User[]) { for (const g of gs) { const u = users.find((x) => x.id === g.userId); if (u) { for (const y of g.ys) { use(y); break; } } } }
