function has(rows: Row[], pairs: [string, number][]) { return pairs.every(([id]) => rows.some((row) => row.id === id)); }
const GROUPS = [{ pairs: [['a', 1]] }];
for (const group of GROUPS) { has(all, group.pairs); }
GROUPS.forEach((group) => { log(group.pairs.length); });
