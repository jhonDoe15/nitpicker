function* values(rows: number[][]) { for (const row of rows) { for (const value of row) { yield value; } } }
for (const value of values(rows)) { totals[value] = 1; }