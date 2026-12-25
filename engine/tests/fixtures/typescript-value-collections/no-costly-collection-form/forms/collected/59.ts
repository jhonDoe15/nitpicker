export function grid(rows: Row[], columns: Column[]) {
  for (const row of rows) {
    for (const column of columns) {
      if (row.key === column.key) mark(row, column);
      else draw(row, column);
    }
  }
}