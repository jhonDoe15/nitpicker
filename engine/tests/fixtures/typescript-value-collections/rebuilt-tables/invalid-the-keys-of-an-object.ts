export const all = (rows: Rows, ids: string[]) => ids.filter((id) => new Set(Object.keys(rows)).has(id));
