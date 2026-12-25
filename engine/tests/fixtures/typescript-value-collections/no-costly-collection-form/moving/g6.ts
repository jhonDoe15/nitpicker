const TABS = ['a', 'b'];
export function f(rows: Row[]) { for (const [i, t] of TABS.entries()) use(i, rows.find((r) => r.id === t)); }
