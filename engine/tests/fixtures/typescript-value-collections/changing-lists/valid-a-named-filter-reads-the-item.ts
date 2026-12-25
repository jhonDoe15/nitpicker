export function all(users: User[], ids: string[]) { for (const id of ids) { function isOther(user: User) { return user.id > id; } if (new Set(users.filter(isOther)).has(id)) { use(id); } } }
