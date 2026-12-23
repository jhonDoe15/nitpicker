export function nul(row: string, col: string, cells: Map<string, number>) {
  cells.set(`${row}\0${col}`, 1);
  cells.set(`${row}-${col}`, 1);
  cells.get(`${row}-${col}`);
}

export function tables(row: string, col: string, chosen: readonly string[]) {
  const rules = new Set(['a/b']);
  const picked = new Set(chosen);
  const types = new Set<string>();
  types.add(row);
  const empty = new Set<string>();
  const joined = new Set([`${row}/${col}`]);
  return [
    rules.has(`${row}/${col}`),
    picked.has(`${row}/${col}`),
    types.has(`${col}.${row}`),
    empty.has(`${col}.${row}`),
    joined.has(`${col}/${row}`),
  ];
}
