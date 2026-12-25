export function all(users: User[], ids: string[]) { for (const id of ids) { const known = new Set(users); if (known.has(id)) { use(id); } } }
