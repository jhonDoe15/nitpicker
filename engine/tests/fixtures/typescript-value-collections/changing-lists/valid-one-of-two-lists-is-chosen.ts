export function all(users: User[], ids: string[]) { for (const id of ids) { if (!new Set(users.length > 0 ? users : ids).has(id)) { use(id); } } }
