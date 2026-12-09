export function f(rows: Row[]) { return ["a", "b"].map((kind) => rows.filter((row) => row.kind === kind)); }
type Row = { kind: string };