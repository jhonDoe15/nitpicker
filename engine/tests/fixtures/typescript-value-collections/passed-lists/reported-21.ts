function has(rows: Row[], pairs: [string, number][]) { return pairs.every(([id]) => rows.some((row) => row.id === id)); }
export const found = has(all, [['a', 1]]) || has(all, load());
