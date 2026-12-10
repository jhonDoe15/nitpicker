function* cells(rows: number[], columns: number[]) { for (const i of rows) { yield [i, columns.length]; } }
for (const [i, j] of cells(rows, columns)) { table[i * width + j] = 0; }