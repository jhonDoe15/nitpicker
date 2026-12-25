const L = { a: 1, b: 2 };
export const f = (rows: Row[]) => Object.keys(L).map((k) => rows.find((r) => r.id === k));
