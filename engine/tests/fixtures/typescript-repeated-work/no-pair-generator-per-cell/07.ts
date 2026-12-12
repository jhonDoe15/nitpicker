declare function cells(rows: number[], columns: number[]): Iterable<[number, number]>;
for (const [i, j] of cells(rows, columns)) { table[i * width + j] = 0; }