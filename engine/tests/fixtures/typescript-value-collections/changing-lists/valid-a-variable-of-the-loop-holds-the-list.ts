export function all(ids: string[]) { for (const id of ids) { let users = read(id); use(new Set(users).has(id)); } }
