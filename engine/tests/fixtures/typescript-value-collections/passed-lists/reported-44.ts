function has(rows: Row[], pairs: [string, number][]) { return pairs.every(([id]) => rows.some((row) => row.id === id)); }
const run = ({ pairs = load() }: Kind) => has(all, pairs);
run({ pairs: [['a', 1]] });
