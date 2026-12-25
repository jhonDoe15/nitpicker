function has(rows: Row[], pairs: [string, number][]) { return pairs.every(([id]) => rows.some((row) => row.id === id)); }
const TABLE = { ...base, one: { pairs: [['a', 1]] } };
has(all, TABLE.one.pairs);
