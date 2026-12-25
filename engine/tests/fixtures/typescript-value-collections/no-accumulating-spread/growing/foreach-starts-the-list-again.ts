export function last(rows: Row[]) {
  let block: Row[] = [];
  rows.forEach((row) => {
    if (row.start) block = [];
    block = [...block, row];
  });
  return block;
}
