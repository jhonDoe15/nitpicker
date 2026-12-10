var cells = function* (rows: number[], columns: number[]) { for (const i of rows) { for (const j of columns) { yield [i, j]; } } };
var cells = 1;
for (const [i, j] of cells(rows, columns)) { table[i * width + j] = 0; }