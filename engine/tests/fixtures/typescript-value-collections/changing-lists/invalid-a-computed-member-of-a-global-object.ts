export function all(users: User[], kind: Kind, ids: string[]) { for (const id of ids) { if (!new Set(users.map((user) => Math[kind](user.level))).has(id)) { use(id); } } }
