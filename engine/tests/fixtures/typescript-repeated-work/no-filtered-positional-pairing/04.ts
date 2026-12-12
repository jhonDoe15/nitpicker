export function f(rows: Row[]) { return rows.filter((r) => r.ok).map((row, i) => use(row.cells[i])); }
declare function use(...xs: unknown[]): void;