
export function find(ids: string[], all: Row[]) { const held = { rows: all }; return ids.map((id) => held.rows.some((row) => row.id === id)); }
