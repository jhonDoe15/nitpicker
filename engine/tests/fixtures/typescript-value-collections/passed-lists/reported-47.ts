function has(rows: Row[], pairs: [string, number][]) { return pairs.every(([id]) => rows.some((row) => row.id === id)); }
const TABLE = { [name]: { pairs: [['a', 1]] } };
has(all, TABLE[name].pairs);
