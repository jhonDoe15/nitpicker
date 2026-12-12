export function f(rows: Row[]) { return rows.filter((r) => r.ok).map((row, i) => { const cells = row.slice();
  return use(cells[i]); }); }
declare function use(...xs: unknown[]): void;