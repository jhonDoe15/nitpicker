const MAP = { a: 1, b: 2 };
export function f(rows: Row[]) { for (const row of rows) for (const e of Object.values(MAP)) { if (e.id === row.id) use(e); } }
