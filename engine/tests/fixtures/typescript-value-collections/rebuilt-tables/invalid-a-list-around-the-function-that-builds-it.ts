export function all(users: User[], ids: string[]) { function isKnown(id: string) { return new Set(users).has(id); } for (const id of ids) { isKnown(id); } }
