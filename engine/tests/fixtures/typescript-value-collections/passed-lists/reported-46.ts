function has(rows: Row[], pairs: [string, number][]) { return pairs.every(([id]) => rows.some((row) => row.id === id)); }
let pairs = [['a', 1]];
has(all, pairs = load());
