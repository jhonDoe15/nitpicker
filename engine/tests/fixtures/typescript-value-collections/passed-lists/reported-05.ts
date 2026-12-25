const STORE = { rows: loadAll() };
const [group] = [STORE];
export function find(ids: string[], all: Row[]) { const held = { rows: all }; return ids.map((id) => group.rows.some((row) => row.id === id)); }
