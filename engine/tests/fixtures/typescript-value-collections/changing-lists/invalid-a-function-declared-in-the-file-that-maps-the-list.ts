function idOf(user: User) { return user.id; }
export function all(users: User[], ids: string[]) { for (const id of ids) { if (!new Set(users.map(idOf)).has(id)) { use(id); } } }
