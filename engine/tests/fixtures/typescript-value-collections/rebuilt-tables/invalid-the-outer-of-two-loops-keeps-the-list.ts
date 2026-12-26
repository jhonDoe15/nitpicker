export function all(users: User[], rows: Row[]) { for (const row of rows) { const known = new Set(users); for (const id of row.ids) { known.has(id); } } }
