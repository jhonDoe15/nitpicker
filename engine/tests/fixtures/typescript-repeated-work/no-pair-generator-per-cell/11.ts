function* cells<R, C>(rows: Iterable<R>, columns: Iterable<C>): Generator<[R, C]> { for (const i of rows) { for (const j of columns) { yield [i, j]; } } }
let i: number, j: number;
for ([i, j] of cells(rows, columns)) { table[i * width + j] = 0; }