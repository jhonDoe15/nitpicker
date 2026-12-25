function has(rows: Row[], pairs: [string, number][]) { return pairs.toReversed().every(([id]) => rows.some((row) => row.id === id)); }
export const found = [{ pairs: [['a', 1]] }].map(({ pairs }) => has(all, pairs));
