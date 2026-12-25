export const all = (users: User[], ids: string[]) => ids.filter((id) => new Set(users.map((user) => user.id)).has(id));
