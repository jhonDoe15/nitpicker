export function all(users: User[], ids: string[]) { for (const id of ids) { if (!new Set(users).has(id)) { console.log(users.length, users.find((user) => user.id === id), users.slice(1)); } } }
