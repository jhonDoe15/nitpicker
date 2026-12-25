let count = 0;
const next = () => count++;
export function all(users: User[], ids: string[]) { for (const id of ids) { if (!new Set(users.map((user) => user.level + next())).has(id)) { use(id); } } }
