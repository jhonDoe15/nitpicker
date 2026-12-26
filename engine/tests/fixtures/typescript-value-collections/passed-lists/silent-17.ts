function has(rows: Row[], pairs: [string, number][]) { return pairs.every(([id]) => rows.some((row) => row.id === id)); }
export const found = (is: boolean) => has(all, is ? [['a', 1]] : [['b', 1]]);
