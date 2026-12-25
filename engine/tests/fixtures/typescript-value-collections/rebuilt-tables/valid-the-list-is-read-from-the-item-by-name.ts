export const all = (rows: Row[]) => rows.map(({ users, id }) => new Set(users).has(id));
