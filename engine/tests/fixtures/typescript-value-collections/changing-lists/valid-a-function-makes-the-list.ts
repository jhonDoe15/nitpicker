export function all(users: User[], ids: string[]) { for (const id of ids) { if (!new Set(read(users)).has(id)) { use(id); } } }
