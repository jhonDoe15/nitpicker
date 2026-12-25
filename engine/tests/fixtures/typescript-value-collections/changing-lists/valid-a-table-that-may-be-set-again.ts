export function all(users: User[], ids: string[]) { for (const id of ids) { let known = new Set(users); use(known.has(id)); } }
