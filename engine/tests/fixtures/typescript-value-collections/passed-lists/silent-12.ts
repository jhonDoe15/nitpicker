function has(rows: Row[], pairs: [string, number][]) { return pairs.every(([id]) => rows.some((row) => row.id === id)); }
const TABLE = { one: { pairs: [['a', 1]] }, two: { pairs: [['b', 1], ['c', 2]] } };
export const found = has(all, TABLE.one.pairs) || has(all, TABLE.two.pairs);
