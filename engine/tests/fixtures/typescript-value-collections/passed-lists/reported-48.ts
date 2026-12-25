function has(rows: Row[], pairs: [string, number][]) { return pairs.every(([id]) => rows.some((row) => row.id === id)); }
has(all, Object.values(TABLE));
