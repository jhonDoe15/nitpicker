const STORE = { rows: loadAll() };
export function find(ids: string[], all: Row[]) { const held = { rows: all }; return ids.map((id) => Object.values(STORE.rows).some((row) => row.id === id)); }
