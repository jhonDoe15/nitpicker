export const dup = (rows: Row[]) => rows.filter((r, i) => rows.findIndex((o) => o.id === r.id) !== i);
