export function all(users: User[], ids: string[]) { const known = new Set(users); return ids.filter((id) => known.has(id)); }
