function has(rows: Row[], pairs: [string, number][]) { return pairs.every(([id]) => rows.some((row) => row.id === id)); }
function run(pairs = load()) { return has(all, pairs); }
run([['a', 1]]);
