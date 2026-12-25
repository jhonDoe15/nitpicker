export function all(users: User[], ids: string[]) { const isKnown = (id: string) => new Set(users).has(id); return ids.filter(isKnown); }
