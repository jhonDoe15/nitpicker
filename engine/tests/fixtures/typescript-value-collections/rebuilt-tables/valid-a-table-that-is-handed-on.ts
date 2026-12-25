export const all = (users: User[], ids: string[]) => ids.map((id) => { const seen = new Set(users); return walk(id, seen); });
