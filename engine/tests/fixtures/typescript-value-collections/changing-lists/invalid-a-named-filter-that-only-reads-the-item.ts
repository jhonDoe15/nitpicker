export function all(users: User[], ids: string[]) { const isOpen = (user: User) => user.open; for (const id of ids) { if (!new Set(users.filter(isOpen)).has(id)) { use(id); } } }
