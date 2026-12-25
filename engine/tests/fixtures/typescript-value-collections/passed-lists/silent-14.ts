function has(rows: Row[], pairs: [string, number][]) { return pairs.every(([id]) => rows.some((row) => row.id === id)); }
const TABLE = { one: { pairs: [['a', 1]] }, two: { pairs: [['b', 1], ['c', 2]] } };
function some(kind: Kind, rows: Row[]) { return has(rows, kind.pairs); }
for (const kind of Object.values(TABLE)) { some(kind, all); }
