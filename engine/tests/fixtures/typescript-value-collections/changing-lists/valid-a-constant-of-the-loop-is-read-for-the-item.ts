export function all(ids: string[]) { for (const id of ids) { const users = read(id); use(new Set(users).has(id)); } }
