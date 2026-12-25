export function all(users: User[], ids: string[]) { for (const id of ids) { if (!new Set(users.map((user) => user.level * Math.random())).has(id)) { use(id); } } }
