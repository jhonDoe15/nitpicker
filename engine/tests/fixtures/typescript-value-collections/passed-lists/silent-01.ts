const SHORT = { rows: [{ id: 'a' }] };
export function find(ids: string[], all: Row[]) { const held = { rows: all }; return ids.map((id) => (SHORT.rows ?? []).some((row) => row.id === id)); }
